//! Tarjeta PNG con el resumen de una comparacion o de un ranking.
//!
//! El texto se dibuja con una fuente de mapa de bits 5x7 incluida en el propio
//! binario, asi que la imagen se genera sin depender de fuentes del sistema ni
//! de un navegador.

use crate::metrics::Rgb8;
use crate::normalize::resize_area;

const BG: (u8, u8, u8) = (14, 16, 22);
const FG: (u8, u8, u8) = (233, 237, 245);
const MUTED: (u8, u8, u8) = (150, 159, 178);
const ACCENT: (u8, u8, u8) = (86, 204, 148);
const RULE: (u8, u8, u8) = (52, 58, 74);

const GLYPH_W: u32 = 5;
const GLYPH_H: u32 = 7;
const TRACKING: u32 = 1;

/// Glifos 5x7 en filas: el bit 4 es la columna izquierda.
const GLYPHS: [(char, [u8; 7]); 50] = [
    ('A', [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
    ('B', [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E]),
    ('C', [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E]),
    ('D', [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E]),
    ('E', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F]),
    ('F', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10]),
    ('G', [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F]),
    ('H', [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
    ('I', [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E]),
    ('J', [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C]),
    ('K', [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11]),
    ('L', [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F]),
    ('M', [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11]),
    ('N', [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11]),
    ('O', [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E]),
    ('P', [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10]),
    ('Q', [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D]),
    ('R', [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11]),
    ('S', [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E]),
    ('T', [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04]),
    ('U', [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E]),
    ('V', [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04]),
    ('W', [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11]),
    ('X', [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11]),
    ('Y', [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04]),
    ('Z', [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F]),
    ('0', [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E]),
    ('1', [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E]),
    ('2', [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F]),
    ('3', [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E]),
    ('4', [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02]),
    ('5', [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E]),
    ('6', [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E]),
    ('7', [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08]),
    ('8', [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E]),
    ('9', [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C]),
    (' ', [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]),
    ('.', [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C]),
    (',', [0x00, 0x00, 0x00, 0x00, 0x0C, 0x04, 0x08]),
    (':', [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00]),
    ('-', [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00]),
    ('%', [0x11, 0x02, 0x04, 0x08, 0x10, 0x01, 0x00]),
    ('/', [0x01, 0x02, 0x04, 0x08, 0x10, 0x00, 0x00]),
    ('(', [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02]),
    (')', [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08]),
    ('+', [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00]),
    ('=', [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00]),
    ('<', [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02]),
    ('>', [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08]),
    ('_', [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F]),
];

fn glyph(c: char) -> [u8; 7] {
    let up = c.to_ascii_uppercase();
    GLYPHS
        .iter()
        .find(|(k, _)| *k == up)
        .map(|(_, g)| *g)
        .unwrap_or([0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04])
}

fn fill_rect(img: &mut Rgb8, x: u32, y: u32, w: u32, h: u32, color: (u8, u8, u8)) {
    let x1 = (x.saturating_add(w)).min(img.width);
    let y1 = (y.saturating_add(h)).min(img.height);
    for yy in y..y1 {
        for xx in x..x1 {
            let i = ((yy as usize) * (img.width as usize) + xx as usize) * 3;
            img.data[i] = color.0;
            img.data[i + 1] = color.1;
            img.data[i + 2] = color.2;
        }
    }
}

/// Ancho en pixeles que ocupa `text` con la escala indicada.
pub fn text_width(text: &str, scale: u32) -> u32 {
    let n = text.chars().count() as u32;
    if n == 0 {
        return 0;
    }
    n * (GLYPH_W + TRACKING) * scale - TRACKING * scale
}

/// Dibuja `text` con la fuente incluida, en mayusculas.
pub fn draw_text(img: &mut Rgb8, x: u32, y: u32, text: &str, scale: u32, color: (u8, u8, u8)) {
    let scale = scale.max(1);
    let mut cursor = x;
    for ch in text.chars() {
        let bits = glyph(ch);
        for (row, mask) in bits.iter().enumerate() {
            for col in 0..GLYPH_W {
                if mask & (1 << (GLYPH_W - 1 - col)) != 0 {
                    fill_rect(
                        img,
                        cursor + col * scale,
                        y + row as u32 * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
        cursor += (GLYPH_W + TRACKING) * scale;
    }
}

fn blit(dst: &mut Rgb8, src: &Rgb8, x: u32, y: u32) {
    for sy in 0..src.height {
        let dy = y + sy;
        if dy >= dst.height {
            break;
        }
        for sx in 0..src.width {
            let dx = x + sx;
            if dx >= dst.width {
                break;
            }
            let s = ((sy as usize) * (src.width as usize) + sx as usize) * 3;
            let d = ((dy as usize) * (dst.width as usize) + dx as usize) * 3;
            dst.data[d..d + 3].copy_from_slice(&src.data[s..s + 3]);
        }
    }
}

const MARGIN: u32 = 48;
const WIDTH: u32 = 1440;
const TITLE_SCALE: u32 = 4;
const SUB_SCALE: u32 = 2;
const ROW_SCALE: u32 = 2;
const ROW_H: u32 = 36;
/// Alto de cada linea del ranking.
const RANK_H: u32 = 30;
/// Fondo de la celda que gana una fila.
const BEST_BG: (u8, u8, u8) = (24, 52, 40);
const GAP: u32 = 24;
/// Escala y separacion de las notas al pie (la explicacion de las metricas).
const NOTE_SCALE: u32 = 1;
const NOTE_GAP: u32 = 6;

fn panel_height(panel: &Rgb8, inner: u32) -> u32 {
    if panel.width == 0 || panel.height == 0 {
        return 0;
    }
    let h = (inner as f64 * panel.height as f64 / panel.width as f64).round() as u32;
    h.max(1)
}

/// Tarjeta PNG con titulo, subtitulo, filas de metricas y paneles de imagen.
pub fn summary_card(
    title: &str,
    subtitle: &str,
    rows: &[(String, String)],
    panels: &[&Rgb8],
) -> Rgb8 {
    let inner = WIDTH - 2 * MARGIN;
    let mut height = MARGIN;
    height += GLYPH_H * TITLE_SCALE + GAP;
    height += GLYPH_H * SUB_SCALE + GAP + 8;
    height += rows.len() as u32 * ROW_H + GAP;
    for panel in panels {
        height += panel_height(panel, inner) + GAP;
    }
    height += MARGIN - GAP;

    let mut img = Rgb8::new(
        WIDTH,
        height,
        vec![0u8; (WIDTH as usize) * (height as usize) * 3],
    );
    fill_rect(&mut img, 0, 0, WIDTH, height, BG);
    fill_rect(&mut img, 0, 0, WIDTH, 6, ACCENT);

    let mut y = MARGIN;
    draw_text(&mut img, MARGIN, y, title, TITLE_SCALE, FG);
    y += GLYPH_H * TITLE_SCALE + GAP;
    draw_text(&mut img, MARGIN, y, subtitle, SUB_SCALE, MUTED);
    y += GLYPH_H * SUB_SCALE + GAP + 8;

    for (label, value) in rows {
        draw_text(&mut img, MARGIN, y + 8, label, ROW_SCALE, MUTED);
        let vw = text_width(value, ROW_SCALE);
        let vx = (WIDTH - MARGIN).saturating_sub(vw);
        draw_text(&mut img, vx, y + 8, value, ROW_SCALE, FG);
        fill_rect(&mut img, MARGIN, y + ROW_H - 6, inner, 1, RULE);
        y += ROW_H;
    }
    y += GAP;

    for panel in panels {
        let h = panel_height(panel, inner);
        if h == 0 {
            continue;
        }
        if let Ok(scaled) = resize_area(panel, inner, h) {
            blit(&mut img, &scaled, MARGIN, y);
        }
        y += h + GAP;
    }
    img
}

/// Un puesto del ranking: quien queda delante y por cuanto.
pub struct RankEntry {
    pub position: u32,
    pub name: String,
    pub composite: f64,
    /// Distancia al primero en puntos del compuesto (0 para el primero).
    pub gap: f64,
}

/// Contenido de la tarjeta de varios proyectos.
pub struct Triptych<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub columns: &'a [&'a str],
    pub rows: &'a [(String, Vec<String>)],
    /// Columna con el mejor valor de cada fila; `None` si la fila no se compara.
    pub best: &'a [Option<usize>],
    pub ranking: &'a [RankEntry],
    /// Frase que dice en una linea quien gana.
    pub verdict: &'a str,
    pub panels: &'a [(&'a str, &'a Rgb8)],
    pub notes: &'a [&'a str],
}

/// Tarjeta PNG de varios proyectos: veredicto, tabla de columnas con el mejor
/// valor marcado, ranking por puesto y un panel por proyecto. Sirve para el
/// informe de una sola imagen, para que se entienda sin leer los numeros.
pub fn triptych_card(t: &Triptych<'_>) -> Rgb8 {
    let Triptych {
        title,
        subtitle,
        columns,
        rows,
        best,
        ranking,
        verdict,
        panels,
        notes,
    } = *t;
    let inner = WIDTH - 2 * MARGIN;
    let ncols = columns.len().max(1) as u32;
    let label_w = inner * 30 / 100;
    let col_w = (inner - label_w) / ncols;

    let npanels = panels.len() as u32;
    let panel_w = (inner - GAP * npanels.saturating_sub(1))
        .checked_div(npanels)
        .unwrap_or(0);
    let panel_h = panels
        .first()
        .map(|(_, p)| panel_height(p, panel_w))
        .unwrap_or(0);

    let mut height = MARGIN;
    height += GLYPH_H * TITLE_SCALE + GAP;
    height += GLYPH_H * SUB_SCALE + GAP + 8;
    height += GLYPH_H * ROW_SCALE + 10;
    height += GLYPH_H * ROW_SCALE + GAP;
    height += GLYPH_H * ROW_SCALE + 12;
    height += rows.len() as u32 * ROW_H + GAP;
    if !ranking.is_empty() {
        height += GLYPH_H * ROW_SCALE + 12;
        height += ranking.len() as u32 * RANK_H + GAP;
    }
    if panel_h > 0 {
        height += GLYPH_H * SUB_SCALE + 10;
        height += panel_h + GAP;
    }
    if !notes.is_empty() {
        height += GAP + 6;
        height += notes.len() as u32 * (GLYPH_H * NOTE_SCALE + NOTE_GAP);
    }
    height += MARGIN - GAP;

    let mut img = Rgb8::new(
        WIDTH,
        height,
        vec![0u8; (WIDTH as usize) * (height as usize) * 3],
    );
    fill_rect(&mut img, 0, 0, WIDTH, height, BG);
    fill_rect(&mut img, 0, 0, WIDTH, 6, ACCENT);

    let mut y = MARGIN;
    draw_text(&mut img, MARGIN, y, title, TITLE_SCALE, FG);
    y += GLYPH_H * TITLE_SCALE + GAP;
    draw_text(&mut img, MARGIN, y, subtitle, SUB_SCALE, MUTED);
    y += GLYPH_H * SUB_SCALE + GAP + 8;

    // El veredicto va antes que los numeros: quien gana, en una linea.
    if !verdict.is_empty() {
        fill_rect(&mut img, MARGIN, y, 4, GLYPH_H * ROW_SCALE, ACCENT);
        draw_text(&mut img, MARGIN + 14, y, verdict, ROW_SCALE, ACCENT);
        y += GLYPH_H * ROW_SCALE + 10;
        let legend = "VERDE = MEJOR DE LA FILA. RANKING POR COMPUESTO.";
        draw_text(&mut img, MARGIN + 14, y, legend, NOTE_SCALE, MUTED);
        y += GLYPH_H * ROW_SCALE + GAP;
    }

    for (i, name) in columns.iter().enumerate() {
        let x = MARGIN + label_w + col_w * i as u32;
        let w = text_width(name, ROW_SCALE);
        draw_text(
            &mut img,
            x + col_w.saturating_sub(w) / 2,
            y,
            name,
            ROW_SCALE,
            ACCENT,
        );
    }
    y += GLYPH_H * ROW_SCALE + 12;

    for (row_index, (label, values)) in rows.iter().enumerate() {
        draw_text(&mut img, MARGIN, y + 8, label, ROW_SCALE, MUTED);
        let winner = best.get(row_index).copied().flatten();
        for (i, value) in values.iter().enumerate() {
            if i as u32 >= ncols {
                break;
            }
            let x = MARGIN + label_w + col_w * i as u32;
            let w = text_width(value, ROW_SCALE);
            let tx = x + col_w.saturating_sub(w) / 2;
            let is_best = winner == Some(i);
            if is_best {
                fill_rect(
                    &mut img,
                    x + 2,
                    y + 2,
                    col_w.saturating_sub(4),
                    ROW_H - 12,
                    BEST_BG,
                );
            }
            let color = if is_best { ACCENT } else { FG };
            draw_text(&mut img, tx, y + 8, value, ROW_SCALE, color);
        }
        fill_rect(&mut img, MARGIN, y + ROW_H - 6, inner, 1, RULE);
        y += ROW_H;
    }
    y += GAP;

    // Ranking por puesto: el primero en verde y la distancia en puntos.
    if !ranking.is_empty() {
        draw_text(&mut img, MARGIN, y, "RANKING", ROW_SCALE, MUTED);
        y += GLYPH_H * ROW_SCALE + 12;
        for entry in ranking {
            let color = if entry.position == 1 { ACCENT } else { FG };
            let head = format!("{} {}", entry.position, entry.name);
            draw_text(&mut img, MARGIN, y, &head, ROW_SCALE, color);
            let tail = if entry.position == 1 {
                format!("{:.2} LIDERA", entry.composite)
            } else {
                format!("{:.2}  -{:.2}", entry.composite, entry.gap)
            };
            let w = text_width(&tail, ROW_SCALE);
            draw_text(
                &mut img,
                (WIDTH - MARGIN).saturating_sub(w),
                y,
                &tail,
                ROW_SCALE,
                color,
            );
            y += RANK_H;
        }
        y += GAP;
    }

    if panel_h > 0 {
        for (i, (name, _)) in panels.iter().enumerate() {
            let x = MARGIN + (panel_w + GAP) * i as u32;
            draw_text(&mut img, x, y, name, SUB_SCALE, FG);
        }
        y += GLYPH_H * SUB_SCALE + 10;
        for (i, (_, panel)) in panels.iter().enumerate() {
            let x = MARGIN + (panel_w + GAP) * i as u32;
            if let Ok(scaled) = resize_area(panel, panel_w, panel_h) {
                blit(&mut img, &scaled, x, y);
            }
        }
        y += panel_h + GAP;
    }

    if !notes.is_empty() {
        y += GAP + 6;
        fill_rect(&mut img, MARGIN, y - GAP / 2, inner, 1, RULE);
        for note in notes {
            draw_text(&mut img, MARGIN, y, note, NOTE_SCALE, MUTED);
            y += GLYPH_H * NOTE_SCALE + NOTE_GAP;
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flat(w: u32, h: u32, v: u8) -> Rgb8 {
        Rgb8::new(w, h, vec![v; (w * h * 3) as usize])
    }

    #[test]
    fn ancho_crece_con_el_texto_y_la_escala() {
        assert_eq!(text_width("", 2), 0);
        assert_eq!(text_width("A", 1), GLYPH_W);
        assert_eq!(text_width("AB", 1), GLYPH_W * 2 + TRACKING);
        assert_eq!(text_width("AB", 2), (GLYPH_W * 2 + TRACKING) * 2);
    }

    #[test]
    fn dibujar_texto_marca_pixeles() {
        let mut img = flat(64, 16, 0);
        draw_text(&mut img, 2, 2, "HOLA", 2, (255, 255, 255));
        let lit = img.data.chunks(3).filter(|p| p[0] > 0).count();
        assert!(lit > 100, "pixeles encendidos: {lit}");
        assert!(lit < img.pixels(), "no debe llenar el lienzo");
    }

    #[test]
    fn texto_fuera_del_lienzo_no_desborda() {
        let mut img = flat(8, 8, 0);
        draw_text(&mut img, 6, 6, "MUCHO TEXTO", 3, (255, 255, 255));
        assert_eq!(img.data.len(), 8 * 8 * 3);
    }

    #[test]
    fn tarjeta_incluye_paneles_y_mide_lo_esperado() {
        let panel = flat(200, 100, 90);
        let rows = vec![
            ("SSIM".to_string(), "0.98765".to_string()),
            ("PSNR".to_string(), "38.20 DB".to_string()),
        ];
        let card = summary_card("COMPARACION", "LARP FRENTE A VODKA", &rows, &[&panel]);
        assert_eq!(card.width, WIDTH);
        assert!(card.height > 300, "alto: {}", card.height);
        let inner = WIDTH - 2 * MARGIN;
        let expected = panel_height(&panel, inner);
        assert_eq!(expected, inner / 2);
        let lit = card.data.chunks(3).filter(|p| p[0] > 60).count();
        assert!(lit > 1000, "pixeles claros: {lit}");
    }

    #[test]
    fn tarjeta_sin_paneles_es_valida() {
        let card = summary_card("RANKING", "SIN CAPTURAS", &[], &[]);
        assert_eq!(card.width, WIDTH);
        assert!(card.height >= MARGIN * 2);
    }

    #[test]
    fn triptico_pone_un_panel_por_proyecto() {
        let a = flat(300, 200, 40);
        let b = flat(300, 200, 120);
        let c = flat(300, 200, 200);
        let rows = vec![
            (
                "COMPUESTO".to_string(),
                vec![
                    "33.24".to_string(),
                    "33.03".to_string(),
                    "24.97".to_string(),
                ],
            ),
            (
                "NITIDEZ".to_string(),
                vec![
                    "0.0722".to_string(),
                    "0.0436".to_string(),
                    "0.0444".to_string(),
                ],
            ),
        ];
        let card = triptych_card(&Triptych {
            title: "CALIDAD GRAFICA",
            subtitle: "KELVAROQ FRENTE A VODKA Y LARP",
            columns: &["KELVAROQ", "VODKA", "LARP"],
            rows: &rows,
            best: &[Some(0), Some(0)],
            ranking: &[],
            verdict: "",
            panels: &[("KELVAROQ", &a), ("VODKA", &b), ("LARP", &c)],
            notes: &["COMPUESTO = 0.35 NITIDEZ + 0.25 DETALLE"],
        });
        assert_eq!(card.width, WIDTH);
        let inner = WIDTH - 2 * MARGIN;
        let panel_w = (inner - GAP * 2) / 3;
        assert_eq!(panel_height(&a, panel_w), panel_w * 200 / 300);
        let lit = card.data.chunks(3).filter(|p| p[0] > 60).count();
        assert!(lit > 5000, "pixeles claros: {lit}");
    }

    #[test]
    fn triptico_sin_paneles_no_desborda() {
        let rows = vec![("COMPUESTO".to_string(), vec!["1".to_string()])];
        let card = triptych_card(&Triptych {
            title: "TITULO",
            subtitle: "SUB",
            columns: &["A"],
            rows: &rows,
            best: &[None],
            ranking: &[],
            verdict: "",
            panels: &[],
            notes: &[],
        });
        assert_eq!(card.width, WIDTH);
        assert_eq!(card.data.len(), (WIDTH * card.height * 3) as usize);
    }

    #[test]
    fn las_notas_crecen_el_alto_y_se_dibujan() {
        let rows = vec![("COMPUESTO".to_string(), vec!["1".to_string()])];
        let base = |notes: &'static [&'static str]| Triptych {
            title: "TITULO",
            subtitle: "SUB",
            columns: &["A"],
            rows: &rows,
            best: &[None],
            ranking: &[],
            verdict: "",
            panels: &[],
            notes,
        };
        let sin = triptych_card(&base(&[]));
        let con = triptych_card(&base(&["UNA NOTA", "OTRA NOTA"]));
        assert_eq!(con.width, WIDTH);
        assert!(
            con.height > sin.height,
            "con notas: {} sin: {}",
            con.height,
            sin.height
        );
        assert_eq!(con.data.len(), (WIDTH * con.height * 3) as usize);
        // La nota va en la banda inferior: alli hay pixeles del color MUTED.
        let desde = (sin.height - MARGIN) * WIDTH;
        let muted = con.data[desde as usize * 3..]
            .chunks(3)
            .filter(|p| (p[0], p[1], p[2]) == MUTED)
            .count();
        assert!(muted > 100, "pixeles de nota: {muted}");
    }

    #[test]
    fn el_ranking_y_el_veredicto_se_dibujan_y_crecen_el_alto() {
        let rows = vec![(
            "COMPUESTO".to_string(),
            vec!["33.24".to_string(), "24.97".to_string()],
        )];
        let ranking: &'static [RankEntry] = Box::leak(
            vec![
                RankEntry {
                    position: 1,
                    name: "KELVAROQ".to_string(),
                    composite: 33.24,
                    gap: 0.0,
                },
                RankEntry {
                    position: 2,
                    name: "LARP".to_string(),
                    composite: 24.97,
                    gap: 8.27,
                },
            ]
            .into_boxed_slice(),
        );
        let base = |ranking: &'static [RankEntry], verdict: &'static str| Triptych {
            title: "TITULO",
            subtitle: "SUB",
            columns: &["KELVAROQ", "LARP"],
            rows: &rows,
            best: &[Some(0)],
            ranking,
            verdict,
            panels: &[],
            notes: &[],
        };
        let sin = triptych_card(&base(&[], ""));
        let con = triptych_card(&base(ranking, "GANA KELVAROQ CON 33.24"));
        assert_eq!(con.width, WIDTH);
        assert!(
            con.height > sin.height,
            "con ranking: {} sin: {}",
            con.height,
            sin.height
        );
        assert_eq!(con.data.len(), (WIDTH * con.height * 3) as usize);
        // El veredicto y el primer puesto van en ACCENT.
        let accent = con
            .data
            .chunks(3)
            .filter(|p| (p[0], p[1], p[2]) == ACCENT)
            .count();
        assert!(accent > 200, "pixeles de acento: {accent}");
        // La celda ganadora lleva el fondo BEST_BG.
        let best_bg = con
            .data
            .chunks(3)
            .filter(|p| (p[0], p[1], p[2]) == BEST_BG)
            .count();
        assert!(best_bg > 500, "pixeles de celda ganadora: {best_bg}");
    }
}
