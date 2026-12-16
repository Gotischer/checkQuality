//! Informes en Markdown y HTML a partir de las metricas.

use crate::inventory::InventoryDiff;
use crate::metrics::ImageMetrics;
use crate::quality::QualityScore;

/// Nivel cualitativo derivado de SSIM y Delta E.
pub fn quality_verdict(m: &ImageMetrics) -> (&'static str, String) {
    if m.ssim >= 0.995 && m.delta_e_mean <= 1.0 {
        (
            "sin diferencia perceptible",
            "Las dos capturas son practicamente la misma imagen.".to_string(),
        )
    } else if m.ssim >= 0.98 && m.delta_e_mean <= 3.0 {
        (
            "diferencia menor",
            "Hay cambios medibles pero por debajo del umbral de atencion visual.".to_string(),
        )
    } else if m.ssim >= 0.90 {
        (
            "diferencia visible",
            "La estructura de la imagen cambia de forma apreciable.".to_string(),
        )
    } else {
        (
            "divergencia grave",
            "Las dos capturas no representan la misma escena o el render difiere por completo."
                .to_string(),
        )
    }
}

/// Formatea el PSNR; `None` significa imagenes identicas.
pub fn fmt_psnr(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("{x:.2} dB"),
        None => "infinito".to_string(),
    }
}

/// Informe Markdown de una comparacion de capturas.
pub fn markdown_images(label_a: &str, label_b: &str, m: &ImageMetrics) -> String {
    let (level, text) = quality_verdict(m);
    let mut s = String::new();
    s.push_str(&format!(
        "# Comparacion grafica: {label_a} vs {label_b}\n\n"
    ));
    s.push_str(&format!("**Veredicto:** {level} — {text}\n\n"));
    s.push_str(&format!(
        "Resolucion comparada: {}x{} ({} pixeles)\n\n",
        m.width, m.height, m.pixels
    ));
    s.push_str("| Metrica | Valor |\n|---|---|\n");
    s.push_str(&format!("| SSIM | {:.5} |\n", m.ssim));
    s.push_str(&format!("| PSNR | {} |\n", fmt_psnr(m.psnr_db)));
    s.push_str(&format!("| MAE | {:.3} niveles |\n", m.mae));
    s.push_str(&format!("| RMSE | {:.3} niveles |\n", m.rmse));
    s.push_str(&format!("| Delta E medio | {:.3} |\n", m.delta_e_mean));
    s.push_str(&format!("| Delta E p95 | {:.3} |\n", m.delta_e_p95));
    s.push_str(&format!(
        "| Pixeles cambiados (> {}) | {:.2} % |\n",
        m.changed_threshold,
        m.changed_ratio * 100.0
    ));
    if let Some(w) = &m.worst_block {
        s.push_str(&format!(
            "| Peor bloque 16x16 | ({}, {}) con MAE {:.2} |\n",
            w.x, w.y, w.mae
        ));
    }
    s.push_str("\n## Artefactos\n\n");
    s.push_str("- `diff.png`: diferencia absoluta amplificada\n");
    s.push_str("- `heatmap.png`: mapa SSIM (verde conservado, rojo perdido)\n");
    s.push_str("- `montage.png`: A, B y diferencia en una sola imagen\n");
    s
}

/// Informe Markdown de una comparacion de inventarios.
pub fn markdown_inventory(d: &InventoryDiff) -> String {
    let mut s = String::new();
    s.push_str(&format!("# Shaders: {} vs {}\n\n", d.a, d.b));
    s.push_str(&format!("**Veredicto:** {}\n\n", d.verdict));
    s.push_str(&format!(
        "Modo: {} frente a {}. Divergencia: {:.1} %.\n\n",
        d.mode_a,
        d.mode_b,
        d.divergence * 100.0
    ));
    s.push_str(&format!("- Shaders identicos: {}\n", d.shaders_identical));
    s.push_str(&format!("- Solo en {}: {}\n", d.a, d.shaders_only_a.len()));
    s.push_str(&format!("- Solo en {}: {}\n", d.b, d.shaders_only_b.len()));
    s.push_str(&format!("- Modificados: {}\n", d.shaders_modified.len()));
    s.push_str(&format!(
        "- Binarios distintos: {}\n\n",
        d.binaries_modified.len()
    ));
    if !d.shaders_modified.is_empty() {
        s.push_str("## Shaders modificados\n\n| Ruta | Bytes A | Bytes B |\n|---|---|---|\n");
        for m in &d.shaders_modified {
            s.push_str(&format!("| {} | {} | {} |\n", m.path, m.bytes_a, m.bytes_b));
        }
        s.push('\n');
    }
    s
}

/// Informe HTML autocontenido que referencia los PNG del mismo directorio.
pub fn html_images(label_a: &str, label_b: &str, m: &ImageMetrics) -> String {
    let (level, text) = quality_verdict(m);
    format!(
        r#"<!doctype html>
<html lang="es"><head><meta charset="utf-8">
<title>Comparacion grafica: {a} vs {b}</title>
<style>
body{{margin:0;background:#0e1016;color:#e9edf5;font:16px/1.5 "Segoe UI",system-ui,sans-serif}}
main{{max-width:1200px;margin:0 auto;padding:40px 24px}}
h1{{font-size:30px;margin:0 0 6px}} .sub{{color:#969fb2;margin:0 0 28px}}
.verdict{{background:#16281f;border-left:4px solid #56cc94;padding:16px 20px;border-radius:10px;margin-bottom:28px}}
.verdict b{{color:#56cc94;text-transform:uppercase;font-size:13px;letter-spacing:.08em}}
table{{border-collapse:collapse;width:100%;margin-bottom:32px}}
th,td{{text-align:left;padding:10px 14px;border-bottom:1px solid #343a4a}}
th{{color:#969fb2;font-weight:600}} td:last-child{{font-variant-numeric:tabular-nums}}
figure{{margin:0 0 28px}} img{{width:100%;border-radius:10px;display:block}}
figcaption{{color:#969fb2;font-size:14px;margin-top:8px}}
</style></head><body><main>
<h1>Comparacion grafica</h1>
<p class="sub">{a} frente a {b} · {w}x{h} px</p>
<div class="verdict"><b>{level}</b><br>{text}</div>
<table>
<tr><th>Metrica</th><th>Valor</th></tr>
<tr><td>SSIM</td><td>{ssim:.5}</td></tr>
<tr><td>PSNR</td><td>{psnr}</td></tr>
<tr><td>MAE</td><td>{mae:.3} niveles</td></tr>
<tr><td>RMSE</td><td>{rmse:.3} niveles</td></tr>
<tr><td>Delta E medio</td><td>{de:.3}</td></tr>
<tr><td>Delta E p95</td><td>{de95:.3}</td></tr>
<tr><td>Pixeles cambiados</td><td>{changed:.2} %</td></tr>
</table>
<figure><img src="montage.png" alt="A, B y diferencia"><figcaption>{a} · {b} · diferencia amplificada</figcaption></figure>
<figure><img src="heatmap.png" alt="Mapa SSIM"><figcaption>Mapa SSIM: verde conservado, rojo perdido</figcaption></figure>
</main></body></html>
"#,
        a = label_a,
        b = label_b,
        w = m.width,
        h = m.height,
        level = level,
        text = text,
        ssim = m.ssim,
        psnr = fmt_psnr(m.psnr_db),
        mae = m.mae,
        rmse = m.rmse,
        de = m.delta_e_mean,
        de95 = m.delta_e_p95,
        changed = m.changed_ratio * 100.0
    )
}

/// Informe HTML autocontenido de un ranking sin referencia.
///
/// `thumbs` lleva, en el mismo orden que `rows`, un data URI PNG por captura.
pub fn html_score(rows: &[(String, QualityScore)], thumbs: &[String]) -> String {
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|a, b| {
        rows[*b]
            .1
            .composite
            .partial_cmp(&rows[*a].1.composite)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut table = String::new();
    for (pos, i) in order.iter().enumerate() {
        let (label, s) = &rows[*i];
        table.push_str(&format!(
            "<tr><td class=\"pos\">{}</td><td>{}</td><td class=\"num strong\">{:.2}</td>\
<td class=\"num\">{:.4}</td><td class=\"num\">{:.4}</td><td class=\"num\">{:.4}</td>\
<td class=\"num\">{:.4}</td><td class=\"num\">{:.4}</td><td class=\"num\">{:.4}</td>\
<td class=\"num\">{:.4}</td><td class=\"num\">{}x{}</td></tr>\n",
            pos + 1,
            label,
            s.composite,
            s.sharpness,
            s.aliasing,
            s.banding,
            s.contrast,
            s.detail,
            s.colorfulness,
            s.blockiness,
            s.width,
            s.height
        ));
    }

    let mut gallery = String::new();
    for i in &order {
        if let Some(uri) = thumbs.get(*i) {
            if !uri.is_empty() {
                gallery.push_str(&format!(
                    "<figure><img src=\"{uri}\" alt=\"{}\"><figcaption>{}</figcaption></figure>\n",
                    rows[*i].0, rows[*i].0
                ));
            }
        }
    }

    let template = r#"<!doctype html>
<html lang="es"><head><meta charset="utf-8">
<title>Ranking de calidad grafica</title>
<style>
body{margin:0;background:#0e1016;color:#e9edf5;font:16px/1.5 "Segoe UI",system-ui,sans-serif}
main{max-width:1400px;margin:0 auto;padding:40px 24px}
h1{font-size:30px;margin:0 0 6px} .sub{color:#969fb2;margin:0 0 28px}
table{border-collapse:collapse;width:100%;margin-bottom:32px;font-size:14px}
th,td{text-align:left;padding:9px 12px;border-bottom:1px solid #343a4a}
th{color:#969fb2;font-weight:600;white-space:nowrap}
td.num{text-align:right;font-variant-numeric:tabular-nums}
td.strong{color:#56cc94;font-weight:700}
td.pos{color:#969fb2;width:32px}
.gallery{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:20px}
figure{margin:0} img{width:100%;border-radius:10px;display:block}
figcaption{color:#969fb2;font-size:13px;margin-top:6px}
</style></head><body><main>
<h1>Ranking de calidad grafica</h1>
<p class="sub">Indice sin referencia · ordenado por compuesto</p>
<table>
<tr><th>#</th><th>Captura</th><th>Compuesto</th><th>Nitidez</th><th>Aliasing</th><th>Banding</th><th>Contraste</th><th>Detalle</th><th>Color</th><th>Bloques</th><th>Tamano</th></tr>
__TABLE__</table>
<div class="gallery">
__GALLERY__</div>
</main></body></html>
"#;
    template
        .replace("__TABLE__", &table)
        .replace("__GALLERY__", &gallery)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::WorstBlock;

    fn metrics(ssim: f64, de: f64) -> ImageMetrics {
        ImageMetrics {
            width: 1920,
            height: 1080,
            pixels: 1920 * 1080,
            mae: 0.5,
            rmse: 1.0,
            psnr_db: Some(48.0),
            ssim,
            delta_e_mean: de,
            delta_e_p95: de * 2.0,
            changed_ratio: 0.01,
            changed_threshold: 2,
            worst_block: Some(WorstBlock {
                x: 16,
                y: 32,
                size: 16,
                mae: 4.0,
            }),
        }
    }

    #[test]
    fn veredictos_por_umbral() {
        assert_eq!(
            quality_verdict(&metrics(1.0, 0.0)).0,
            "sin diferencia perceptible"
        );
        assert_eq!(quality_verdict(&metrics(0.99, 2.0)).0, "diferencia menor");
        assert_eq!(quality_verdict(&metrics(0.95, 5.0)).0, "diferencia visible");
        assert_eq!(quality_verdict(&metrics(0.5, 30.0)).0, "divergencia grave");
    }

    #[test]
    fn markdown_incluye_metricas_y_artefactos() {
        let md = markdown_images("larp", "vodka", &metrics(0.97, 2.5));
        assert!(md.contains("larp vs vodka"));
        assert!(md.contains("SSIM"));
        assert!(md.contains("diff.png"));
        assert!(md.contains("diferencia visible"));
    }

    #[test]
    fn html_score_ordena_y_embebe_miniaturas() {
        let rows = vec![
            ("plana".to_string(), score_row(20.0)),
            ("nitida".to_string(), score_row(80.0)),
        ];
        let thumbs = vec!["data:image/png;base64,AAA".to_string(), String::new()];
        let html = html_score(&rows, &thumbs);
        assert!(html.starts_with("<!doctype html>"));
        let pos_nitida = html.find("nitida").unwrap();
        let pos_plana = html.find("plana").unwrap();
        assert!(pos_nitida < pos_plana, "el mayor compuesto va primero");
        assert!(html.contains("data:image/png;base64,AAA"));
        assert!(!html.contains("__TABLE__"));
    }

    fn score_row(composite: f64) -> QualityScore {
        QualityScore {
            width: 1920,
            height: 1080,
            sharpness: 0.5,
            aliasing: 0.1,
            banding: 0.2,
            contrast: 0.4,
            colorfulness: 0.3,
            blockiness: 0.05,
            detail: 0.6,
            composite,
        }
    }

    #[test]
    fn html_escapa_estructura_minima() {
        let html = html_images("larp", "vodka", &metrics(0.999, 0.4));
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("montage.png"));
        assert!(html.contains("sin diferencia perceptible"));
    }
}
