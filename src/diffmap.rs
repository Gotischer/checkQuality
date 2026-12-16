//! Mapas visuales de diferencia: diferencia amplificada, calor SSIM y montaje.

use crate::metrics::{ssim_map, Rgb8};

/// Diferencia absoluta amplificada por `gain`, en escala de grises.
pub fn amplified_diff(a: &Rgb8, b: &Rgb8, gain: u32) -> Rgb8 {
    let mut out = Vec::with_capacity(a.data.len());
    for (x, y) in a.data.iter().zip(b.data.iter()) {
        let d = x.abs_diff(*y) as u32 * gain;
        out.push(d.min(255) as u8);
    }
    Rgb8::new(a.width, a.height, out)
}

/// Mapa de calor SSIM: rojo donde la estructura se pierde, verde donde se conserva.
pub fn ssim_heatmap(a: &Rgb8, b: &Rgb8, block: u32) -> Rgb8 {
    let block = block.max(1);
    let mut out = vec![0u8; a.data.len()];
    for blk in ssim_map(a, b, block) {
        let s = blk.ssim.clamp(-1.0, 1.0);
        let t = ((s + 1.0) / 2.0) as f32;
        let (r, g) = ((1.0 - t) * 255.0, t * 255.0);
        let x1 = (blk.x + block).min(a.width);
        let y1 = (blk.y + block).min(a.height);
        for y in blk.y..y1 {
            for x in blk.x..x1 {
                let i = ((y as usize) * (a.width as usize) + x as usize) * 3;
                out[i] = r as u8;
                out[i + 1] = g as u8;
                out[i + 2] = 0;
            }
        }
    }
    Rgb8::new(a.width, a.height, out)
}

/// Montaje horizontal de paneles del mismo alto.
pub fn montage(panels: &[&Rgb8], gap: u32) -> Rgb8 {
    let height = panels.iter().map(|p| p.height).max().unwrap_or(0);
    let width: u32 =
        panels.iter().map(|p| p.width).sum::<u32>() + gap * panels.len().saturating_sub(1) as u32;
    let mut out = vec![0u8; (width as usize) * (height as usize) * 3];
    let mut cursor = 0u32;
    for panel in panels {
        for y in 0..panel.height {
            for x in 0..panel.width {
                let src = ((y as usize) * (panel.width as usize) + x as usize) * 3;
                let dst = ((y as usize) * (width as usize) + (cursor + x) as usize) * 3;
                out[dst..dst + 3].copy_from_slice(&panel.data[src..src + 3]);
            }
        }
        cursor += panel.width + gap;
    }
    Rgb8::new(width, height, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(w: u32, h: u32, v: u8) -> Rgb8 {
        Rgb8::new(w, h, vec![v; (w * h * 3) as usize])
    }

    #[test]
    fn diff_identica_es_negra() {
        let a = flat(8, 8, 40);
        let d = amplified_diff(&a, &a, 8);
        assert!(d.data.iter().all(|v| *v == 0));
    }

    #[test]
    fn diff_amplifica_y_satura() {
        let a = flat(4, 4, 0);
        let b = flat(4, 4, 100);
        let d = amplified_diff(&a, &b, 4);
        assert!(d.data.iter().all(|v| *v == 255));
    }

    #[test]
    fn montaje_suma_anchos_y_huecos() {
        let a = flat(10, 6, 0);
        let b = flat(20, 6, 255);
        let m = montage(&[&a, &b], 4);
        assert_eq!(m.width, 34);
        assert_eq!(m.height, 6);
        assert_eq!(m.pixel(0, 0), (0, 0, 0));
        assert_eq!(m.pixel(33, 0), (255, 255, 255));
    }

    #[test]
    fn heatmap_identica_es_verde() {
        let a = flat(16, 16, 90);
        let h = ssim_heatmap(&a, &a, 8);
        assert!(h.data.chunks(3).all(|p| p[1] > 200 && p[0] < 40));
    }
}
