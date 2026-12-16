//! Punto de entrada de gfxcompare.

mod cli;
mod menu;

use clap::Parser;
use cli::{Cli, Command, KelvaroqAction};
use gfxcompare::card;
use gfxcompare::diffmap::{amplified_diff, montage, ssim_heatmap};
use gfxcompare::fairness;
use gfxcompare::image_io::{load_rgb8, save_rgb8};
use gfxcompare::inventory;
use gfxcompare::kelvaroq;
use gfxcompare::mcp::Process;
use gfxcompare::metrics;
use gfxcompare::quality;
use gfxcompare::report;
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        if let Err(err) = menu::run() {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
        return;
    }
    let dropped: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    if gfxcompare::ux::all_images(&dropped) {
        let result = if dropped.len() == 2 {
            run_compare(
                &dropped[0],
                &dropped[1],
                CompareOptions {
                    threshold: 2,
                    gain: 8,
                    out_dir: Some(PathBuf::from("out/comparacion")),
                    json: false,
                    normalize: true,
                    image: None,
                },
            )
        } else {
            run_score(
                &dropped,
                &[],
                Some(PathBuf::from("out/score.json")),
                None,
                None,
                true,
            )
        };
        if let Err(err) = result {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
        return;
    }

    let cli = Cli::parse();
    let result = match cli.command {
        None => menu::run(),
        Some(Command::Scan { root, project, out }) => run_scan(&root, project, out),
        Some(Command::Shaders {
            a,
            b,
            name_a,
            name_b,
            out,
        }) => run_shaders(&a, &b, name_a, name_b, out),
        Some(Command::Compare {
            a,
            b,
            threshold,
            gain,
            out_dir,
            json,
            normalize,
            image,
        }) => run_compare(
            &a,
            &b,
            CompareOptions {
                threshold,
                gain,
                out_dir,
                json,
                normalize,
                image,
            },
        ),
        Some(Command::Kelvaroq { action }) => run_kelvaroq(action),
        Some(Command::Fairness {
            a,
            b,
            name_a,
            name_b,
            out,
            plan,
            interactive,
            apply,
        }) => run_fairness(
            &a,
            &b,
            FairnessOptions {
                name_a,
                name_b,
                out,
                plan,
                interactive,
                apply,
            },
        ),
        Some(Command::Score {
            images,
            labels,
            out,
            html,
            image,
            skip_loading,
        }) => run_score(&images, &labels, out, html, image, skip_loading),
        Some(Command::Frames { paths, out, json }) => run_frames(&paths, out, json),
        Some(Command::Resumen {
            score,
            out,
            title,
            subtitle,
        }) => run_resumen(&score, &out, title, subtitle),
    };
    if let Err(err) = result {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

fn project_name(root: &Path, given: Option<String>) -> String {
    given.unwrap_or_else(|| {
        root.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("proyecto")
            .to_string()
    })
}

fn run_scan(
    root: &Path,
    project: Option<String>,
    out: Option<std::path::PathBuf>,
) -> Result<(), String> {
    let name = project_name(root, project);
    let inv = inventory::scan(root, &name)?;
    let json = serde_json::to_string_pretty(&inv).map_err(|e| e.to_string())?;
    match out {
        Some(path) => {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
            }
            std::fs::write(&path, &json)
                .map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))?;
            println!(
                "{}: modo {}, {} shaders, {} binarios, {} ajustes -> {}",
                name,
                inv.mode,
                inv.summary.shader_count,
                inv.summary.binary_count,
                inv.summary.settings_count,
                path.display()
            );
        }
        None => println!("{json}"),
    }
    Ok(())
}

fn run_shaders(
    a: &Path,
    b: &Path,
    name_a: Option<String>,
    name_b: Option<String>,
    out: Option<std::path::PathBuf>,
) -> Result<(), String> {
    let inv_a = inventory::scan(a, &project_name(a, name_a))?;
    let inv_b = inventory::scan(b, &project_name(b, name_b))?;
    let diff = inventory::compare(&inv_a, &inv_b);
    let json = serde_json::to_string_pretty(&diff).map_err(|e| e.to_string())?;
    match out {
        Some(path) => {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("no se pudo crear {}: {e}", parent.display()))?;
                }
            }
            std::fs::write(&path, &json)
                .map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))?;
            println!("{}", report::markdown_inventory(&diff));
            println!("JSON -> {}", path.display());
        }
        None => println!("{json}"),
    }
    Ok(())
}

/// Opciones del subcomando `compare`.
struct CompareOptions {
    threshold: u8,
    gain: u32,
    out_dir: Option<PathBuf>,
    json: bool,
    normalize: bool,
    image: Option<PathBuf>,
}

fn run_compare(a: &Path, b: &Path, opts: CompareOptions) -> Result<(), String> {
    let CompareOptions {
        threshold,
        gain,
        out_dir,
        json,
        normalize,
        image,
    } = opts;
    let mut img_a = load_rgb8(a)?;
    let mut img_b = load_rgb8(b)?;
    if normalize {
        let (na, nb) = gfxcompare::normalize::to_common_size(&img_a, &img_b)?;
        if na.width != img_a.width || na.height != img_a.height {
            eprintln!(
                "normalizado a {}x{} (A era {}x{}, B era {}x{})",
                na.width, na.height, img_a.width, img_a.height, img_b.width, img_b.height
            );
        }
        img_a = na;
        img_b = nb;
    }
    let m = metrics::compare(&img_a, &img_b, threshold)?;

    if json || out_dir.is_none() {
        println!(
            "{}",
            serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?
        );
    }

    if let Some(dir) = out_dir {
        let label_a = a.file_stem().and_then(|s| s.to_str()).unwrap_or("A");
        let label_b = b.file_stem().and_then(|s| s.to_str()).unwrap_or("B");
        let (level, text, card) =
            write_artifacts(&dir, &img_a, &img_b, &m, gain, label_a, label_b)?;
        if let Some(path) = &image {
            save_rgb8(&card, path)?;
            println!("Tarjeta PNG -> {}", path.display());
        }
        println!("Veredicto: {level} — {text}");
        println!(
            "SSIM {:.5} · PSNR {} · dE {:.3}",
            m.ssim,
            report::fmt_psnr(m.psnr_db),
            m.delta_e_mean
        );
        println!("Artefactos en {}", dir.display());
    }
    Ok(())
}

/// Escribe metricas, PNG e informes de una comparacion y devuelve el veredicto.
fn write_artifacts(
    dir: &Path,
    img_a: &metrics::Rgb8,
    img_b: &metrics::Rgb8,
    m: &metrics::ImageMetrics,
    gain: u32,
    label_a: &str,
    label_b: &str,
) -> Result<(&'static str, String, metrics::Rgb8), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("no se pudo crear {}: {e}", dir.display()))?;
    let diff = amplified_diff(img_a, img_b, gain);
    let heat = ssim_heatmap(img_a, img_b, 8);
    let mont = montage(&[img_a, img_b, &diff], 8);
    save_rgb8(&diff, &dir.join("diff.png"))?;
    save_rgb8(&heat, &dir.join("heatmap.png"))?;
    save_rgb8(&mont, &dir.join("montage.png"))?;
    std::fs::write(
        dir.join("metrics.json"),
        serde_json::to_string_pretty(m).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("informe.md"),
        report::markdown_images(label_a, label_b, m),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("informe.html"),
        report::html_images(label_a, label_b, m),
    )
    .map_err(|e| e.to_string())?;
    let (level, text) = report::quality_verdict(m);
    let card = card::summary_card(
        "COMPARACION GRAFICA",
        &format!("{label_a} frente a {label_b} - {}x{} px", m.width, m.height),
        &compare_rows(m, level),
        &[&mont, &heat],
    );
    save_rgb8(&card, &dir.join("resumen.png"))?;
    Ok((level, text, card))
}

fn compare_rows(m: &metrics::ImageMetrics, level: &str) -> Vec<(String, String)> {
    let mut rows = vec![
        ("Veredicto".to_string(), level.to_string()),
        ("SSIM".to_string(), format!("{:.5}", m.ssim)),
        ("PSNR".to_string(), report::fmt_psnr(m.psnr_db)),
        ("MAE".to_string(), format!("{:.3} niveles", m.mae)),
        ("RMSE".to_string(), format!("{:.3} niveles", m.rmse)),
        (
            "Delta E medio".to_string(),
            format!("{:.3}", m.delta_e_mean),
        ),
        ("Delta E p95".to_string(), format!("{:.3}", m.delta_e_p95)),
        (
            "Pixeles cambiados".to_string(),
            format!("{:.2} %", m.changed_ratio * 100.0),
        ),
    ];
    if let Some(w) = &m.worst_block {
        rows.push((
            "Peor bloque 16x16".to_string(),
            format!("({}, {}) MAE {:.2}", w.x, w.y, w.mae),
        ));
    }
    rows
}

/// Opciones del subcomando `fairness`.
struct FairnessOptions {
    name_a: Option<String>,
    name_b: Option<String>,
    out: Option<std::path::PathBuf>,
    plan: bool,
    interactive: bool,
    apply: bool,
}

fn run_score(
    images: &[PathBuf],
    labels: &[String],
    out: Option<std::path::PathBuf>,
    html: Option<PathBuf>,
    image: Option<PathBuf>,
    skip_loading: bool,
) -> Result<(), String> {
    if images.is_empty() {
        return Err("no se indico ninguna captura".to_string());
    }
    let mut rows = Vec::new();
    let mut dropped: Vec<(String, gfxcompare::frames::FrameVerdict)> = Vec::new();
    for (i, path) in images.iter().enumerate() {
        let img = load_rgb8(path)?;
        let label = labels.get(i).cloned().unwrap_or_else(|| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("captura")
                .to_string()
        });
        let (score, verdict) = gfxcompare::frames::inspect(&img);
        if skip_loading && verdict.loading {
            dropped.push((label, verdict));
            continue;
        }
        rows.push((label, path.display().to_string(), score));
    }

    if !dropped.is_empty() {
        println!(
            "Descartadas {} capturas por parecer carga, menu o tarjeta de titulo:",
            dropped.len()
        );
        for (label, v) in &dropped {
            println!(
                "  {:<28} confianza {:.2}  {}",
                label,
                v.confidence,
                v.reasons.join(", ")
            );
        }
        println!();
    }
    if rows.is_empty() {
        return Err("todas las capturas se descartaron como pantalla de carga".to_string());
    }

    println!(
        "{:<28} {:>9} {:>9} {:>8} {:>8} {:>8} {:>8} {:>7}",
        "captura", "compuesto", "nitidez", "alias", "banding", "contraste", "detalle", "color"
    );
    for (label, _, s) in &rows {
        println!(
            "{:<28} {:>9.2} {:>9.4} {:>8.4} {:>8.4} {:>9.4} {:>8.4} {:>7.4}",
            label,
            s.composite,
            s.sharpness,
            s.aliasing,
            s.banding,
            s.contrast,
            s.detail,
            s.colorfulness
        );
    }

    let mut ranked: Vec<&(String, String, quality::QualityScore)> = rows.iter().collect();
    ranked.sort_by(|a, b| {
        b.2.composite
            .partial_cmp(&a.2.composite)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    println!("\nRanking por indice compuesto:");
    for (pos, (label, _, s)) in ranked.iter().enumerate() {
        println!("  {}. {} — {:.2}", pos + 1, label, s.composite);
    }

    let html_path = html.or_else(|| {
        out.as_ref()
            .and_then(|p| p.parent())
            .map(|d| d.join("informe.html"))
    });
    let image_path = image.or_else(|| {
        out.as_ref()
            .and_then(|p| p.parent())
            .map(|d| d.join("resumen.png"))
    });

    if let Some(path) = out {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("no se pudo crear {}: {e}", parent.display()))?;
            }
        }
        let json = serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?;
        std::fs::write(&path, json)
            .map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))?;
        println!("JSON -> {}", path.display());
    }

    if html_path.is_some() || image_path.is_some() {
        let mut thumbs = Vec::with_capacity(rows.len());
        let mut uris = Vec::with_capacity(rows.len());
        for (_, path, _) in &rows {
            let img = load_rgb8(Path::new(path))?;
            let w = 480.min(img.width.max(1));
            let h =
                ((img.height as f64 * w as f64 / img.width.max(1) as f64).round() as u32).max(1);
            let small = gfxcompare::normalize::resize_area(&img, w, h)?;
            uris.push(data_uri(&small)?);
            thumbs.push(small);
        }

        if let Some(path) = html_path {
            let scored: Vec<(String, quality::QualityScore)> = rows
                .iter()
                .map(|(label, _, s)| (label.clone(), s.clone()))
                .collect();
            write_file(&path, report::html_score(&scored, &uris).as_bytes())?;
            println!("HTML -> {}", path.display());
        }

        if let Some(path) = image_path {
            let height = 240u32;
            let scaled: Vec<metrics::Rgb8> = thumbs
                .iter()
                .map(|t| {
                    let w = ((t.width as f64 * height as f64 / t.height.max(1) as f64).round()
                        as u32)
                        .max(1);
                    gfxcompare::normalize::resize_area(t, w, height)
                })
                .collect::<Result<Vec<_>, _>>()?;
            let refs: Vec<&metrics::Rgb8> = scaled.iter().collect();
            let sheet = montage(&refs, 12);
            let mut rank: Vec<(String, String)> = ranked
                .iter()
                .take(10)
                .enumerate()
                .map(|(pos, (label, _, s))| {
                    (
                        format!("{}. {}", pos + 1, label),
                        format!("{:.2}", s.composite),
                    )
                })
                .collect();
            rank.push(("Capturas".to_string(), rows.len().to_string()));
            let card = card::summary_card(
                "RANKING DE CALIDAD",
                "INDICE SIN REFERENCIA - ORDENADO POR COMPUESTO",
                &rank,
                &[&sheet],
            );
            save_rgb8(&card, &path)?;
            println!("Tarjeta PNG -> {}", path.display());
        }
    }
    Ok(())
}

fn run_frames(paths: &[PathBuf], out: Option<PathBuf>, json: bool) -> Result<(), String> {
    let mut files: Vec<PathBuf> = Vec::new();
    for path in paths {
        if path.is_dir() {
            let mut inside: Vec<PathBuf> = std::fs::read_dir(path)
                .map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_file() && gfxcompare::ux::is_image_path(p))
                .collect();
            inside.sort();
            files.extend(inside);
        } else if path.is_file() {
            files.push(path.clone());
        } else {
            return Err(format!("no existe: {}", path.display()));
        }
    }
    if files.is_empty() {
        return Err("no se encontro ninguna captura".to_string());
    }

    let mut report = Vec::new();
    for path in &files {
        let img = load_rgb8(path)?;
        let (score, verdict) = gfxcompare::frames::inspect(&img);
        report.push(serde_json::json!({
            "captura": path.display().to_string(),
            "nombre": path.file_name().and_then(|n| n.to_str()).unwrap_or(""),
            "carga": verdict.loading,
            "confianza": verdict.confidence,
            "color_dominante": verdict.uniform_share,
            "luma_media": verdict.mean_luma,
            "motivos": verdict.reasons,
            "compuesto": score.composite,
        }));
    }

    println!(
        "{:<34} {:>8} {:>8} {:>9} {:>8}",
        "captura", "veredicto", "confianza", "dominante", "compuesto"
    );
    for row in &report {
        let name = row["nombre"].as_str().unwrap_or("");
        let carga = row["carga"].as_bool().unwrap_or(false);
        println!(
            "{:<34} {:>8} {:>8.2} {:>8.0}% {:>8.2}",
            name,
            if carga { "CARGA" } else { "mundo" },
            row["confianza"].as_f64().unwrap_or(0.0),
            row["color_dominante"].as_f64().unwrap_or(0.0) * 100.0,
            row["compuesto"].as_f64().unwrap_or(0.0)
        );
    }

    let loading = report
        .iter()
        .filter(|r| r["carga"].as_bool().unwrap_or(false))
        .count();
    println!(
        "\n{} capturas: {} de mundo, {} de carga o menu",
        report.len(),
        report.len() - loading,
        loading
    );

    let payload = serde_json::json!({
        "total": report.len(),
        "mundo": report.len() - loading,
        "carga": loading,
        "umbral": gfxcompare::frames::LOADING_THRESHOLD,
        "frames": report,
    });
    let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    if json {
        println!("{text}");
    }
    if let Some(path) = out {
        write_file(&path, text.as_bytes())?;
        println!("JSON -> {}", path.display());
    }
    Ok(())
}

fn data_uri(img: &metrics::Rgb8) -> Result<String, String> {
    use base64::Engine;
    let bytes = gfxcompare::image_io::encode_png(img)?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("no se pudo crear {}: {e}", parent.display()))?;
        }
    }
    std::fs::write(path, bytes).map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))
}

fn run_fairness(a: &Path, b: &Path, opts: FairnessOptions) -> Result<(), String> {
    let FairnessOptions {
        name_a,
        name_b,
        out,
        plan,
        interactive,
        apply,
    } = opts;
    let label_a = name_a.unwrap_or_else(|| {
        a.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("A")
            .to_string()
    });
    let label_b = name_b.unwrap_or_else(|| {
        b.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("B")
            .to_string()
    });
    let sa = fairness::load(a)?;
    let sb = fairness::load(b)?;

    if plan || interactive {
        let equalize = fairness::equalize(&sa, &sb, &label_a, &label_b);
        println!("{}", equalize.verdict);
        for (i, entry) in equalize.entries.iter().enumerate() {
            let action = match entry.action {
                fairness::PlanAction::Set => "igualar",
                fairness::PlanAction::Verify => "comprobar",
                fairness::PlanAction::NotExposed => "no expuesto",
            };
            println!(
                "  {:>2}. [{}] {}: {} -> {}",
                i + 1,
                action,
                entry.key,
                entry.candidate.as_deref().unwrap_or("(ausente)"),
                entry.reference.as_deref().unwrap_or("(ausente)")
            );
        }
        let json = serde_json::to_string_pretty(&equalize).map_err(|e| e.to_string())?;
        if let Some(path) = out {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("no se pudo crear {}: {e}", parent.display()))?;
                }
            }
            std::fs::write(&path, &json)
                .map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))?;
            println!("JSON -> {}", path.display());
        }
        if interactive {
            let chosen = ask_selection(&equalize)?;
            if apply && !chosen.is_empty() {
                let changes: Vec<(String, String)> = chosen
                    .iter()
                    .map(|e| (e.key.clone(), e.reference.clone().unwrap_or_default()))
                    .filter(|(_, v)| !v.is_empty())
                    .collect();
                let report = fairness::apply_file(b, &changes)?;
                println!("{}", report.verdict);
                for change in &report.applied {
                    println!(
                        "  {}: {} -> {}",
                        change.key,
                        change.from.as_deref().unwrap_or("(vacio)"),
                        change.to
                    );
                }
                if !report.skipped.is_empty() {
                    println!("  no escritas: {}", report.skipped.join(", "));
                }
            } else if apply {
                println!("sin cambios que escribir");
            }
        } else if apply {
            return Err(
                "--apply necesita --interactive para elegir que ajustes escribir".to_string(),
            );
        }
        return Ok(());
    }

    let report = fairness::check(&sa, &sb, &label_a, &label_b);
    let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    match out {
        Some(path) => {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("no se pudo crear {}: {e}", parent.display()))?;
                }
            }
            std::fs::write(&path, &json)
                .map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))?;
            println!("{}", report.verdict);
            for d in &report.differences {
                println!(
                    "  {}: {} frente a {}{}",
                    d.key,
                    d.a.as_deref().unwrap_or("(ausente)"),
                    d.b.as_deref().unwrap_or("(ausente)"),
                    if d.indeterminate {
                        " [indeterminado]"
                    } else {
                        ""
                    }
                );
            }
            for d in report.unverifiable.iter().take(10) {
                println!(
                    "  solo un lado: {} = {}",
                    d.key,
                    d.a.as_deref().or(d.b.as_deref()).unwrap_or("(ausente)")
                );
            }
            if report.unverifiable.len() > 10 {
                println!("  ... y {} claves mas", report.unverifiable.len() - 10);
            }
            println!("JSON -> {}", path.display());
        }
        None => println!("{json}"),
    }
    if !report.comparable {
        return Err(report.verdict);
    }
    Ok(())
}

/// Pregunta por consola que ajustes del plan aplicar y devuelve los elegidos.
fn ask_selection(plan: &fairness::EqualizePlan) -> Result<Vec<fairness::PlanEntry>, String> {
    use std::io::Write;
    if plan.entries.is_empty() {
        return Ok(Vec::new());
    }
    print!("\nCuales igualar? (all, none, 1,3 o 2-4) [none]: ");
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .map_err(|e| format!("no se pudo leer la seleccion: {e}"))?;
    let chosen = fairness::parse_selection(&line, plan.entries.len())?;
    if chosen.is_empty() {
        println!("sin cambios seleccionados");
        return Ok(Vec::new());
    }
    let selected: Vec<fairness::PlanEntry> =
        chosen.iter().map(|i| plan.entries[*i].clone()).collect();
    println!("seleccionados {} ajustes:", selected.len());
    for entry in &selected {
        println!(
            "  {} = {}",
            entry.key,
            entry.reference.as_deref().unwrap_or("(ausente)")
        );
    }
    Ok(selected)
}

fn run_kelvaroq(action: KelvaroqAction) -> Result<(), String> {
    match action {
        KelvaroqAction::Shots { run, cli, out_dir } => {
            let path = kelvaroq::find_cli(cli.as_deref())?;
            let mut process = Process::spawn(&path)?;
            let shots = kelvaroq::list_shots(&mut process, &run)?;
            if shots.is_empty() {
                println!("{run}: sin capturas");
                return Ok(());
            }
            for shot in &shots {
                match out_dir {
                    Some(ref dir) => {
                        let img = kelvaroq::get_shot(
                            &mut process,
                            &run,
                            &shot.name,
                            kelvaroq::MAX_WIDTH_LIMIT,
                        )?;
                        let file = dir.join(format!("{}.png", shot.name));
                        save_rgb8(&img, &file)?;
                        println!(
                            "{} -> {} ({}x{})",
                            shot.name,
                            file.display(),
                            img.width,
                            img.height
                        );
                    }
                    None => println!(
                        "{} zona {:?} hora {:?} punto {:?}",
                        shot.name, shot.zone, shot.hour, shot.point
                    ),
                }
            }
            Ok(())
        }
        KelvaroqAction::Compare {
            run_a,
            run_b,
            cli,
            out_dir,
            max_width,
            threshold,
            gain,
        } => {
            let path = kelvaroq::find_cli(cli.as_deref())?;
            let mut process = Process::spawn(&path)?;
            let shots_a = kelvaroq::list_shots(&mut process, &run_a)?;
            let shots_b = kelvaroq::list_shots(&mut process, &run_b)?;
            let names = kelvaroq::paired_names(&shots_a, &shots_b);
            if names.is_empty() {
                return Err(format!(
                    "{run_a} y {run_b} no comparten capturas: {} frente a {}",
                    shots_a.len(),
                    shots_b.len()
                ));
            }
            let dir = out_dir.unwrap_or_else(|| Path::new("out/kelvaroq").to_path_buf());
            println!("{} capturas emparejadas", names.len());
            for name in &names {
                let img_a = kelvaroq::get_shot(&mut process, &run_a, name, max_width)?;
                let img_b = kelvaroq::get_shot(&mut process, &run_b, name, max_width)?;
                let m = metrics::compare(&img_a, &img_b, threshold)?;
                let (level, _, _) =
                    write_artifacts(&dir.join(name), &img_a, &img_b, &m, gain, &run_a, &run_b)?;
                println!(
                    "{name}: SSIM {:.5} · PSNR {} · dE {:.3} · {level}",
                    m.ssim,
                    report::fmt_psnr(m.psnr_db),
                    m.delta_e_mean
                );
            }
            println!("Artefactos en {}", dir.display());
            Ok(())
        }
    }
}

/// Fila del JSON de `score`: etiqueta, ruta y medidas.
type ScoreRow = (String, String, quality::QualityScore);
/// Proyecto y sus capturas.
type ScoreGroup<'a> = (String, Vec<&'a ScoreRow>);
/// Nombre de una metrica, como leerla y con cuantos decimales mostrarla.
/// Etiqueta, extractor, decimales y si un valor alto es un defecto.
type Metric = (&'static str, fn(&quality::QualityScore) -> f64, usize, bool);

/// Explicacion de las metricas al pie de la tarjeta: que mide cada una, como se
/// forma el compuesto y que salvedades tiene. La fuente 5x7 solo tiene ASCII en
/// mayusculas, asi que aqui no hay acentos ni minusculas.
const METRIC_NOTES: [&str; 7] = [
    "ESCALA: CADA METRICA VA DE 0 A 1; SOLO EL COMPUESTO VA DE 0 A 100. NINGUNA ES UN PORCENTAJE.",
    "NITIDEZ = DESVIACION DEL LAPLACIANO / 255. DETALLE = ENTROPIA DE LUMA / 8. CONTRASTE = DESVIACION TIPICA / 128.",
    "COLOR = HASLER Y SUSSTRUNK. ALIASING = ALTA FRECUENCIA DONDE EL GRADIENTE < 6, / 32. BANDING = TRAMOS PLANOS.",
    "BLOCKINESS = (GRADIENTE EN BORDES 8X8 / INTERIOR - 1) / 4. ALTO ES MEJOR SALVO ALIASING, BANDING Y BLOCKINESS.",
    "COMPUESTO = 0.35 NITIDEZ + 0.25 DETALLE + 0.20 CONTRASTE + 0.20 COLOR - 0.5 X (0.45 ALIASING + 0.30 BANDING + 0.25 BLOCKINESS).",
    "LOS PESOS SON UNA ELECCION, NO UNA LEY. BANDING Y NITIDEZ SE OPONEN: UNA IMAGEN BORROSA TAMBIEN TIENE TRAMOS PLANOS.",
    "EL INDICE DEPENDE DE LA ESCENA: COMPARA GRUPOS COMPARABLES (DIA CON DIA) Y MIRA LAS METRICAS, NO SOLO EL COMPUESTO.",
];

/// Agrupa el JSON de `score` por proyecto y dibuja una sola tarjeta PNG.
fn run_resumen(
    score: &Path,
    out: &Path,
    title: Option<String>,
    subtitle: Option<String>,
) -> Result<(), String> {
    let text = std::fs::read_to_string(score)
        .map_err(|e| format!("no se pudo leer {}: {e}", score.display()))?;
    let rows: Vec<ScoreRow> =
        serde_json::from_str(&text).map_err(|e| format!("JSON invalido: {e}"))?;
    if rows.is_empty() {
        return Err("el JSON no tiene capturas".to_string());
    }

    // El proyecto es la etiqueta hasta el primer guion: `vodka-7996` es vodka.
    let mut groups: Vec<ScoreGroup> = Vec::new();
    for row in &rows {
        let name = row
            .0
            .split('-')
            .next()
            .unwrap_or(&row.0)
            .to_ascii_uppercase();
        match groups.iter_mut().find(|(k, _)| *k == name) {
            Some((_, v)) => v.push(row),
            None => groups.push((name, vec![row])),
        }
    }

    let mean = |v: &[&ScoreRow], f: fn(&quality::QualityScore) -> f64| {
        v.iter().map(|r| f(&r.2)).sum::<f64>() / v.len() as f64
    };
    groups.sort_by(|a, b| {
        mean(&b.1, |s| s.composite)
            .partial_cmp(&mean(&a.1, |s| s.composite))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let names: Vec<&str> = groups.iter().map(|(k, _)| k.as_str()).collect();
    let mut table: Vec<(String, Vec<String>)> = Vec::new();
    let mut best: Vec<Option<usize>> = Vec::new();
    let metricas: [Metric; 7] = [
        ("COMPUESTO", |s| s.composite, 2, false),
        ("NITIDEZ", |s| s.sharpness, 4, false),
        ("ALIASING", |s| s.aliasing, 4, true),
        ("BANDING", |s| s.banding, 4, true),
        ("CONTRASTE", |s| s.contrast, 4, false),
        ("DETALLE", |s| s.detail, 4, false),
        ("COLOR", |s| s.colorfulness, 4, false),
    ];
    for (label, f, dec, lower_is_better) in metricas {
        let medias: Vec<f64> = groups.iter().map(|(_, v)| mean(v, f)).collect();
        let values = medias.iter().map(|m| format!("{:.*}", dec, m)).collect();
        // El mejor de la fila: el mayor, o el menor si un valor alto es defecto.
        let winner = medias
            .iter()
            .enumerate()
            .fold(None::<(usize, f64)>, |acc, (i, m)| match acc {
                None => Some((i, *m)),
                Some((bi, bm)) => {
                    let better = if lower_is_better { *m < bm } else { *m > bm };
                    Some(if better { (i, *m) } else { (bi, bm) })
                }
            })
            .map(|(i, _)| i);
        best.push(winner);
        table.push((label.to_string(), values));
    }
    table.push((
        "CAPTURAS".to_string(),
        groups.iter().map(|(_, v)| v.len().to_string()).collect(),
    ));
    best.push(None);

    // Panel de cada proyecto: su captura con el compuesto mas alto.
    let mut panels: Vec<(&str, metrics::Rgb8)> = Vec::new();
    for (name, v) in &groups {
        let best = v
            .iter()
            .max_by(|a, b| {
                a.2.composite
                    .partial_cmp(&b.2.composite)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .ok_or_else(|| format!("{name} sin capturas"))?;
        panels.push((name.as_str(), load_rgb8(Path::new(&best.1))?));
    }
    let refs: Vec<(&str, &metrics::Rgb8)> = panels.iter().map(|(n, i)| (*n, i)).collect();

    // Ranking por compuesto: puesto, valor y distancia al primero.
    let lider = groups
        .first()
        .map(|(_, v)| mean(v, |s| s.composite))
        .unwrap_or(0.0);
    let ranking: Vec<card::RankEntry> = groups
        .iter()
        .enumerate()
        .map(|(i, (name, v))| {
            let composite = mean(v, |s| s.composite);
            card::RankEntry {
                position: i as u32 + 1,
                name: name.clone(),
                composite,
                gap: lider - composite,
            }
        })
        .collect();
    let verdict = match ranking.split_first() {
        Some((first, rest)) if !rest.is_empty() => {
            let cola: Vec<String> = rest
                .iter()
                .map(|e| format!("{} A -{:.2}", e.name, e.gap))
                .collect();
            format!(
                "GANA {} CON {:.2}. {}",
                first.name,
                first.composite,
                cola.join(". ")
            )
        }
        Some((first, _)) => format!("SOLO {} CON {:.2}", first.name, first.composite),
        None => String::new(),
    };

    let card = card::triptych_card(&card::Triptych {
        title: &title.unwrap_or_else(|| "CALIDAD GRAFICA".to_string()),
        subtitle: &subtitle
            .unwrap_or_else(|| "INDICE SIN REFERENCIA, PROMEDIO POR PROYECTO".to_string()),
        columns: &names,
        rows: &table,
        best: &best,
        ranking: &ranking,
        verdict: &verdict,
        panels: &refs,
        notes: &METRIC_NOTES,
    });
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("no se pudo crear {}: {e}", parent.display()))?;
        }
    }
    save_rgb8(&card, out)?;
    println!("Tarjeta PNG -> {}", out.display());
    Ok(())
}
