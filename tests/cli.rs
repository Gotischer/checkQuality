//! Pruebas de integracion de la CLI: ejecutan el binario real de punta a punta.

use gfxcompare::image_io::save_rgb8;
use gfxcompare::metrics::Rgb8;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_gfxcompare")
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gfxcompare_it_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, bytes).unwrap();
}

fn gradient(w: u32, h: u32, shift: u8) -> Rgb8 {
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            data.push(((x * 3 + shift as u32) % 256) as u8);
            data.push(((y * 5 + shift as u32) % 256) as u8);
            data.push((((x + y) * 2 + shift as u32) % 256) as u8);
        }
    }
    Rgb8::new(w, h, data)
}

#[test]
fn scan_detecta_shaders_binarios_y_ajustes() {
    let root = temp_dir("scan");
    write(
        &root.join("shaders/replace/a.hlsl"),
        b"float4 main() : SV_Target { return 0; }",
    );
    write(&root.join("shaders/replace/b.hlsli"), b"#define X 1");
    write(&root.join("crates/larp-gpu/src/lib.rs"), b"// gpu");
    write(&root.join("settings.ini"), b"upscaler = dlss");
    write(
        &root.join("bin/larp.exe"),
        b"MZ\x00\x00shader-replace\x00ps_6_0\x00",
    );

    let out = root.join("inv.json");
    let status = Command::new(bin())
        .args(["scan"])
        .arg(&root)
        .args(["--project", "larp", "--out"])
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());

    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(json["project"], "larp");
    assert_eq!(json["mode"], "mixed");
    assert_eq!(json["summary"]["shader_count"], 2);
    assert_eq!(json["summary"]["binary_count"], 1);
    assert_eq!(json["summary"]["settings_count"], 1);
    assert!(json["summary"]["binary_shader_hits"].as_u64().unwrap() >= 2);
    let areas = json["summary"]["areas"].as_array().unwrap();
    assert!(areas.iter().any(|a| a == "gpu"));
    assert!(areas.iter().any(|a| a == "shader-replace"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn shaders_detecta_modificados_y_exclusivos() {
    let a = temp_dir("sh_a");
    let b = temp_dir("sh_b");
    write(&a.join("shaders/replace/comun.hlsl"), b"igual");
    write(&a.join("shaders/replace/cambia.hlsl"), b"version a");
    write(&a.join("shaders/replace/solo_a.hlsl"), b"solo a");
    write(&b.join("shaders/replace/comun.hlsl"), b"igual");
    write(
        &b.join("shaders/replace/cambia.hlsl"),
        b"version b distinta",
    );
    write(&b.join("shaders/replace/solo_b.hlsl"), b"solo b");

    let out = a.join("sub/dir/diff.json");
    let status = Command::new(bin())
        .arg("shaders")
        .arg(&a)
        .arg(&b)
        .args(["--name-a", "larp", "--name-b", "vodka", "--out"])
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());

    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(json["shaders_identical"], 1);
    assert_eq!(json["shaders_modified"].as_array().unwrap().len(), 1);
    assert_eq!(json["shaders_only_a"][0], "shaders/replace/solo_a.hlsl");
    assert_eq!(json["shaders_only_b"][0], "shaders/replace/solo_b.hlsl");
    assert!(json["divergence"].as_f64().unwrap() > 0.5);
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

#[test]
fn compare_genera_artefactos_e_informe() {
    let dir = temp_dir("cmp");
    let a = dir.join("a.png");
    let b = dir.join("b.png");
    save_rgb8(&gradient(64, 48, 0), &a).unwrap();
    save_rgb8(&gradient(64, 48, 0), &b).unwrap();
    let out = dir.join("salida");

    let status = Command::new(bin())
        .arg("compare")
        .arg(&a)
        .arg(&b)
        .args(["--out-dir"])
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());

    for name in [
        "diff.png",
        "heatmap.png",
        "montage.png",
        "resumen.png",
        "metrics.json",
        "informe.md",
        "informe.html",
    ] {
        assert!(out.join(name).exists(), "falta {name}");
    }
    let m: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("metrics.json")).unwrap()).unwrap();
    assert_eq!(m["ssim"].as_f64().unwrap(), 1.0);
    assert_eq!(m["mae"].as_f64().unwrap(), 0.0);
    assert!(
        m["psnr_db"].is_null(),
        "PSNR infinito se serializa como null"
    );
    let html = std::fs::read_to_string(out.join("informe.html")).unwrap();
    assert!(html.contains("sin diferencia perceptible"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn compare_rechaza_dimensiones_distintas() {
    let dir = temp_dir("cmp_bad");
    let a = dir.join("a.png");
    let b = dir.join("b.png");
    save_rgb8(&gradient(32, 32, 0), &a).unwrap();
    save_rgb8(&gradient(16, 16, 0), &b).unwrap();

    let output = Command::new(bin())
        .arg("compare")
        .arg(&a)
        .arg(&b)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("dimensiones distintas"), "stderr: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn score_puntua_y_ordena_capturas() {
    let dir = temp_dir("score");
    let a = dir.join("nitida.png");
    let b = dir.join("plana.png");
    let mut data = Vec::new();
    for y in 0..64u32 {
        for x in 0..64u32 {
            let v = if ((x / 8) + (y / 8)) % 2 == 0 { 0 } else { 255 };
            data.extend_from_slice(&[v, v, v]);
        }
    }
    save_rgb8(&Rgb8::new(64, 64, data), &a).unwrap();
    save_rgb8(&Rgb8::new(64, 64, vec![128u8; 64 * 64 * 3]), &b).unwrap();
    let out = dir.join("score.json");

    let output = Command::new(bin())
        .arg("score")
        .arg(&a)
        .arg(&b)
        .args(["--label", "nitida", "--label", "plana", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "stdout: {stdout}");
    assert!(stdout.contains("Ranking"), "{stdout}");

    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let rows = json.as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0][0], "nitida");
    assert!(rows[0][2]["composite"].as_f64().unwrap() > rows[1][2]["composite"].as_f64().unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn compare_guarda_tarjeta_en_ruta_explicita() {
    let dir = temp_dir("cmp_image");
    let a = dir.join("a.png");
    let b = dir.join("b.png");
    save_rgb8(&gradient(48, 32, 0), &a).unwrap();
    save_rgb8(&gradient(48, 32, 12), &b).unwrap();
    let out = dir.join("salida");
    let card = dir.join("tarjeta/resumen.png");

    let output = Command::new(bin())
        .arg("compare")
        .arg(&a)
        .arg(&b)
        .arg("--out-dir")
        .arg(&out)
        .arg("--image")
        .arg(&card)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(card.exists(), "falta la tarjeta en la ruta pedida");
    let img = gfxcompare::image_io::load_rgb8(&card).unwrap();
    assert_eq!(img.width, 1440);
    assert!(img.height > 200);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn score_genera_html_y_tarjeta_junto_al_json() {
    let dir = temp_dir("score_html");
    let a = dir.join("nitida.png");
    let b = dir.join("plana.png");
    save_rgb8(&gradient(64, 64, 0), &a).unwrap();
    save_rgb8(&Rgb8::new(64, 64, vec![90u8; 64 * 64 * 3]), &b).unwrap();
    let out = dir.join("sub/score.json");

    let output = Command::new(bin())
        .arg("score")
        .arg(&a)
        .arg(&b)
        .args(["--label", "nitida", "--label", "plana", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let html = dir.join("sub/informe.html");
    let card = dir.join("sub/resumen.png");
    assert!(html.exists(), "falta informe.html");
    assert!(card.exists(), "falta resumen.png");
    let text = std::fs::read_to_string(&html).unwrap();
    assert!(
        text.contains("data:image/png;base64,"),
        "sin miniaturas embebidas"
    );
    assert!(text.contains("nitida"));
    let img = gfxcompare::image_io::load_rgb8(&card).unwrap();
    assert_eq!(img.width, 1440);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn score_acepta_rutas_explicitas_de_html_e_imagen() {
    let dir = temp_dir("score_paths");
    let a = dir.join("a.png");
    save_rgb8(&gradient(40, 40, 5), &a).unwrap();
    let html = dir.join("r/ranking.html");
    let card = dir.join("r/ranking.png");

    let output = Command::new(bin())
        .arg("score")
        .arg(&a)
        .arg("--html")
        .arg(&html)
        .arg("--image")
        .arg(&card)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(html.exists());
    assert!(card.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn score_sin_capturas_es_error() {
    let output = Command::new(bin()).arg("score").output().unwrap();
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("ninguna captura"), "stderr: {err}");
}

#[test]
fn fairness_plan_igual_a_referencia() {
    let dir = temp_dir("fair_plan");
    let reference = dir.join("kelvaroq.json");
    let candidate = dir.join("larp.ini");
    std::fs::write(
        &reference,
        r#"{"settings":{"upscaler":"dlss","upscaler_mode":"custom","bvh_quality":"ultra"}}"#,
    )
    .unwrap();
    std::fs::write(
        &candidate,
        "[picture]\nupscaler = dlss\nupscaler_mode = quality\n",
    )
    .unwrap();
    let out = dir.join("plan.json");

    let output = Command::new(bin())
        .arg("fairness")
        .arg(&reference)
        .arg(&candidate)
        .args([
            "--name-a", "kelvaroq", "--name-b", "larp", "--plan", "--out",
        ])
        .arg(&out)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "stdout: {stdout}");
    assert!(stdout.contains("upscaler_mode"), "{stdout}");
    assert!(stdout.contains("no expuesto"), "{stdout}");

    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(json["settable"], 1);
    assert_eq!(json["not_exposed"], 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fairness_sin_plan_rechaza_con_codigo_uno() {
    let dir = temp_dir("fair_reject");
    let a = dir.join("a.ini");
    let b = dir.join("b.ini");
    std::fs::write(&a, "[picture]\nupscaler = dlss\n").unwrap();
    std::fs::write(&b, "[picture]\nupscaler = fsr\n").unwrap();

    let output = Command::new(bin())
        .arg("fairness")
        .arg(&a)
        .arg(&b)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("NO son comparables"), "stderr: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn compare_normaliza_tamanos_distintos() {
    let dir = temp_dir("cmp_norm");
    let a = dir.join("a.png");
    let b = dir.join("b.png");
    save_rgb8(&gradient(64, 48, 0), &a).unwrap();
    save_rgb8(&gradient(32, 24, 0), &b).unwrap();

    let output = Command::new(bin())
        .arg("compare")
        .arg(&a)
        .arg(&b)
        .arg("--normalize")
        .arg("--json")
        .output()
        .unwrap();
    assert!(output.status.success());
    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout debe ser JSON");
    assert_eq!(json["width"], 32);
    assert_eq!(json["height"], 24);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn compare_emite_json_por_stdout() {
    let dir = temp_dir("cmp_json");
    let a = dir.join("a.png");
    let b = dir.join("b.png");
    save_rgb8(&gradient(24, 24, 0), &a).unwrap();
    save_rgb8(&gradient(24, 24, 9), &b).unwrap();

    let output = Command::new(bin())
        .arg("compare")
        .arg(&a)
        .arg(&b)
        .arg("--json")
        .output()
        .unwrap();
    assert!(output.status.success());
    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout debe ser JSON");
    assert!(json["ssim"].as_f64().unwrap() < 1.0);
    assert!(json["changed_ratio"].as_f64().unwrap() > 0.0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Pantalla de carga sintetica: fondo negro con una banda clara, como un logo.
fn loading_screen(w: u32, h: u32) -> Rgb8 {
    let mut data = vec![0u8; (w * h * 3) as usize];
    for y in (h / 2 - h / 8)..(h / 2 + h / 8) {
        for x in (w / 4)..(w * 3 / 4) {
            let i = ((y * w + x) * 3) as usize;
            data[i] = 240;
            data[i + 1] = 240;
            data[i + 2] = 240;
        }
    }
    Rgb8::new(w, h, data)
}

#[test]
fn frames_separa_carga_de_mundo() {
    let dir = temp_dir("frames_split");
    let carga = dir.join("frame-16.png");
    let mundo = dir.join("frame-512.png");
    save_rgb8(&loading_screen(128, 128), &carga).unwrap();
    save_rgb8(&gradient(128, 128, 3), &mundo).unwrap();
    let json_path = dir.join("frames.json");

    let output = Command::new(bin())
        .arg("frames")
        .arg(&dir)
        .arg("--out")
        .arg(&json_path)
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("CARGA"), "stdout: {text}");
    assert!(text.contains("1 de mundo, 1 de carga"), "stdout: {text}");

    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&json_path).unwrap()).unwrap();
    assert_eq!(json["total"].as_u64(), Some(2));
    assert_eq!(json["carga"].as_u64(), Some(1));
    assert_eq!(json["mundo"].as_u64(), Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn score_skip_loading_descarta_la_pantalla_de_carga() {
    let dir = temp_dir("score_skip");
    let carga = dir.join("carga.png");
    let mundo = dir.join("mundo.png");
    save_rgb8(&loading_screen(128, 128), &carga).unwrap();
    save_rgb8(&gradient(128, 128, 7), &mundo).unwrap();

    let output = Command::new(bin())
        .arg("score")
        .arg(&carga)
        .arg(&mundo)
        .arg("--label")
        .arg("carga")
        .arg("--label")
        .arg("mundo")
        .arg("--skip-loading")
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Descartadas 1"), "stdout: {text}");
    let ranking = text.split("Ranking por indice compuesto:").nth(1).unwrap();
    assert!(ranking.contains("mundo"), "ranking: {ranking}");
    assert!(!ranking.contains("carga"), "ranking: {ranking}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn score_sin_skip_loading_puntua_todo() {
    let dir = temp_dir("score_noskip");
    let carga = dir.join("carga.png");
    save_rgb8(&loading_screen(128, 128), &carga).unwrap();

    let output = Command::new(bin())
        .arg("score")
        .arg(&carga)
        .arg("--label")
        .arg("carga")
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(!text.contains("Descartadas"), "stdout: {text}");
    assert!(text.contains("carga"), "stdout: {text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn score_skip_loading_falla_si_todo_es_carga() {
    let dir = temp_dir("score_all_loading");
    let carga = dir.join("carga.png");
    save_rgb8(&loading_screen(128, 128), &carga).unwrap();

    let output = Command::new(bin())
        .arg("score")
        .arg(&carga)
        .arg("--skip-loading")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("pantalla de carga"), "stderr: {text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resumen_agrupa_por_proyecto_y_escribe_png() {
    let dir = temp_dir("resumen");
    let a = dir.join("a.png");
    let b = dir.join("b.png");
    save_rgb8(&gradient(160, 120, 1), &a).unwrap();
    save_rgb8(&gradient(160, 120, 2), &b).unwrap();

    let json = dir.join("score.json");
    let output = Command::new(bin())
        .arg("score")
        .arg(&a)
        .arg(&b)
        .arg("--label")
        .arg("kelvaroq-z1")
        .arg("--label")
        .arg("vodka-1")
        .arg("--out")
        .arg(&json)
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);

    let png = dir.join("informe.png");
    let output = Command::new(bin())
        .arg("resumen")
        .arg(&json)
        .arg("--out")
        .arg(&png)
        .arg("--title")
        .arg("CALIDAD")
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Tarjeta PNG"), "stdout: {text}");

    let card = gfxcompare::image_io::load_rgb8(&png).unwrap();
    assert_eq!(card.width, 1440);
    assert!(card.height > 400, "alto: {}", card.height);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resumen_falla_con_json_vacio() {
    let dir = temp_dir("resumen_vacio");
    let json = dir.join("score.json");
    std::fs::write(&json, "[]").unwrap();
    let output = Command::new(bin())
        .arg("resumen")
        .arg(&json)
        .arg("--out")
        .arg(dir.join("x.png"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("no tiene capturas"), "stderr: {text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scan_lee_el_layout_de_shadder_y_ignora_los_sidecars() {
    // SHADDER guarda los shaders en shaders/replace con sidecars .interface y
    // .views, y los desactivados en shaders/disabled. Solo los .hlsl y .hlsli
    // son shaders: los sidecars no deben contarse.
    let root = temp_dir("shadder");
    write(
        &root.join("shaders/replace/002e93a6cc2aa355.compute.hlsl"),
        b"RWTexture2D<float4> out_tex;",
    );
    write(
        &root.join("shaders/replace/002e93a6cc2aa355.compute.interface"),
        b"u0",
    );
    write(
        &root.join("shaders/replace/002e93a6cc2aa355.compute.views"),
        b"v0",
    );
    write(
        &root.join("shaders/replace/trace_shadow_rays.hlsli"),
        b"float3 ray;",
    );
    write(
        &root.join("shaders/disabled/a6a6702e5c2a8ba9.mesh.hlsl"),
        b"struct V;",
    );
    write(&root.join("apps/larp/shadder_v10.rc"), b"1 VERSIONINFO");

    let out = root.join("scan.json");
    let output = Command::new(bin())
        .arg("scan")
        .arg(&root)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let text = std::fs::read_to_string(&out).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let shaders = json["shaders"].as_array().unwrap();
    let names: Vec<&str> = shaders
        .iter()
        .map(|s| s["path"].as_str().unwrap())
        .collect();
    assert_eq!(shaders.len(), 3, "shaders: {names:?}");
    assert!(names.iter().any(|n| n.ends_with("trace_shadow_rays.hlsli")));
    assert!(names
        .iter()
        .any(|n| n.ends_with("a6a6702e5c2a8ba9.mesh.hlsl")));
    assert!(
        !names
            .iter()
            .any(|n| n.ends_with(".interface") || n.ends_with(".views")),
        "los sidecars no son shaders: {names:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn fairness_lee_los_ajustes_de_shadder() {
    // SHADDER hereda de larp el ini con seccion [picture].
    let dir = temp_dir("shadder_fairness");
    let a = dir.join("kelvaroq.json");
    let b = dir.join("settings.ini");
    std::fs::write(
        &a,
        r#"{"upscaler":"dlss","upscaler_mode":"custom","render_scale":"77%"}"#,
    )
    .unwrap();
    std::fs::write(
        &b,
        "; SHADDER v10\n[picture]\nupscaler = dlss\nupscaler_mode = custom\nrender_scale = 77%\n",
    )
    .unwrap();

    let out = dir.join("fairness.json");
    let output = Command::new(bin())
        .arg("fairness")
        .arg(&a)
        .arg(&b)
        .arg("--name-a")
        .arg("kelvaroq")
        .arg("--name-b")
        .arg("shadder")
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let text = std::fs::read_to_string(&out).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["comparable"], true, "json: {text}");
    assert_eq!(json["differences"].as_array().unwrap().len(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
