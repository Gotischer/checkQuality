//! Metricas de calidad sin referencia: miden una sola imagen.
//!
//! Sirven para comparar capturas de escenas distintas, que es el caso de
//! proyectos que no comparten encuadre. Cada metrica aisla un defecto o una
//! virtud concreta; el indice compuesto solo resume, no sustituye al detalle.

use crate::color::luma;
use crate::metrics::Rgb8;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Medidas de calidad de una imagen, normalizadas a 0..1 salvo el compuesto.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualityScore {
    pub width: u32,
    pub height: u32,
    /// Varianza del laplaciano normalizada: mas alto es mas nitido.
    pub sharpness: f64,
    /// Energia de alta frecuencia en zonas planas: mas alto es mas aliasing.
    pub aliasing: f64,
    /// Proporcion de tramos planos: mas alto es mas banding.
    pub banding: f64,
    /// Desviacion tipica de luminancia: mas alto es mas rango dinamico.
    pub contrast: f64,
    /// Metricas de Hasler y Susstrunk: mas alto es mas colorido.
    pub colorfulness: f64,
    /// Discontinuidad en bordes de bloque 8x8: mas alto es mas compresion.
    pub blockiness: f64,
    /// Entropia de luminancia normalizada: mas alto es mas detalle.
    pub detail: f64,
    /// Indice compuesto 0..100.
    pub composite: f64,
}

fn to_gray(img: &Rgb8) -> Vec<f64> {
    (0..img.pixels())
        .into_par_iter()
        .map(|i| {
            let x = i as u32 % img.width;
            let y = i as u32 / img.width;
            let p = img.pixel(x, y);
            luma(p.0, p.1, p.2)
        })
        .collect()
}

/// Varianza del laplaciano sobre gris, normalizada por el rango dinamico.
pub fn sharpness(gray: &[f64], width: u32, height: u32) -> f64 {
    if width < 3 || height < 3 {
        return 0.0;
    }
    let w = width as usize;
    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    let mut n = 0usize;
    for y in 1..height as usize - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let lap = 4.0 * gray[i] - gray[i - 1] - gray[i + 1] - gray[i - w] - gray[i + w];
            sum += lap;
            sum_sq += lap * lap;
            n += 1;
        }
    }
    if n == 0 {
        return 0.0;
    }
    let mean = sum / n as f64;
    let var = (sum_sq / n as f64) - mean * mean;
    (var.max(0.0).sqrt() / 255.0).clamp(0.0, 1.0)
}

/// Energia de alta frecuencia en zonas planas: aproxima el aliasing.
///
/// Se mide la diferencia entre un pixel y la media de sus vecinos solo donde el
/// gradiente local es bajo, de modo que un borde real no cuenta como aliasing.
pub fn aliasing(gray: &[f64], width: u32, height: u32) -> f64 {
    if width < 3 || height < 3 {
        return 0.0;
    }
    let w = width as usize;
    let mut sum = 0.0;
    let mut n = 0usize;
    for y in 1..height as usize - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let neighbours = [gray[i - 1], gray[i + 1], gray[i - w], gray[i + w]];
            let mean = neighbours.iter().sum::<f64>() / 4.0;
            let grad = neighbours
                .iter()
                .map(|v| (v - mean).abs())
                .fold(0.0f64, f64::max);
            if grad < 6.0 {
                sum += (gray[i] - mean).abs();
                n += 1;
            }
        }
    }
    if n == 0 {
        return 0.0;
    }
    ((sum / n as f64) / 32.0).clamp(0.0, 1.0)
}

/// Proporcion de tramos planos en horizontal: aproxima el banding.
pub fn banding(gray: &[f64], width: u32, height: u32) -> f64 {
    if width < 2 || height < 2 {
        return 0.0;
    }
    let w = width as usize;
    let mut plateaus = 0usize;
    let mut total = 0usize;
    for y in 0..height as usize {
        for x in 1..w {
            let i = y * w + x;
            if (gray[i] - gray[i - 1]).abs() < 0.5 {
                plateaus += 1;
            }
            total += 1;
        }
    }
    if total == 0 {
        return 0.0;
    }
    (plateaus as f64 / total as f64).clamp(0.0, 1.0)
}

/// Desviacion tipica de luminancia normalizada.
pub fn contrast(gray: &[f64]) -> f64 {
    if gray.is_empty() {
        return 0.0;
    }
    let n = gray.len() as f64;
    let mean = gray.iter().sum::<f64>() / n;
    let var = gray.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / n;
    (var.max(0.0).sqrt() / 128.0).clamp(0.0, 1.0)
}

/// Metricas de Hasler y Susstrunk sobre los canales de color.
pub fn colorfulness(img: &Rgb8) -> f64 {
    let n = img.pixels().max(1) as f64;
    let (mut srg, mut syb) = (0.0, 0.0);
    let (mut srg2, mut syb2) = (0.0, 0.0);
    for i in 0..img.pixels() {
        let x = i as u32 % img.width;
        let y = i as u32 / img.width;
        let (r, g, b) = img.pixel(x, y);
        let (r, g, b) = (r as f64, g as f64, b as f64);
        let rg = r - g;
        let yb = 0.5 * (r + g) - b;
        srg += rg;
        syb += yb;
        srg2 += rg * rg;
        syb2 += yb * yb;
    }
    let mrg = srg / n;
    let myb = syb / n;
    let vrg = srg2 / n - mrg * mrg;
    let vyb = syb2 / n - myb * myb;
    let std = (vrg.max(0.0) + vyb.max(0.0)).sqrt();
    let mean = (mrg * mrg + myb * myb).sqrt();
    ((std + 0.3 * mean) / 128.0).clamp(0.0, 1.0)
}

/// Discontinuidad en los bordes de bloque 8x8: aproxima artefactos de compresion.
pub fn blockiness(gray: &[f64], width: u32, height: u32) -> f64 {
    if width < 16 || height < 16 {
        return 0.0;
    }
    let w = width as usize;
    let mut on_edge = 0.0;
    let mut on_edge_n = 0usize;
    let mut inside = 0.0;
    let mut inside_n = 0usize;
    for y in 0..height as usize {
        for x in 1..w {
            let i = y * w + x;
            let d = (gray[i] - gray[i - 1]).abs();
            if x % 8 == 0 {
                on_edge += d;
                on_edge_n += 1;
            } else {
                inside += d;
                inside_n += 1;
            }
        }
    }
    if on_edge_n == 0 || inside_n == 0 {
        return 0.0;
    }
    let a = on_edge / on_edge_n as f64;
    let b = inside / inside_n as f64;
    if b <= 0.0 {
        return 0.0;
    }
    (((a / b) - 1.0) / 4.0).clamp(0.0, 1.0)
}

/// Entropia de luminancia normalizada a 0..1.
pub fn detail(gray: &[f64]) -> f64 {
    if gray.is_empty() {
        return 0.0;
    }
    let mut hist = [0usize; 256];
    for v in gray {
        let bin = (*v).round().clamp(0.0, 255.0) as usize;
        hist[bin] += 1;
    }
    let n = gray.len() as f64;
    let mut h = 0.0;
    for count in hist {
        if count > 0 {
            let p = count as f64 / n;
            h -= p * p.log2();
        }
    }
    (h / 8.0).clamp(0.0, 1.0)
}

/// Calcula todas las metricas de una imagen.
pub fn score(img: &Rgb8) -> QualityScore {
    let gray = to_gray(img);
    let sharp = sharpness(&gray, img.width, img.height);
    let alias = aliasing(&gray, img.width, img.height);
    let band = banding(&gray, img.width, img.height);
    let cont = contrast(&gray);
    let color = colorfulness(img);
    let block = blockiness(&gray, img.width, img.height);
    let det = detail(&gray);

    // Nitidez y detalle suman; aliasing, banding y blockiness restan.
    let positive = 0.35 * sharp + 0.25 * det + 0.20 * cont + 0.20 * color;
    let negative = 0.45 * alias + 0.30 * band + 0.25 * block;
    let composite = ((positive - 0.5 * negative).clamp(0.0, 1.0)) * 100.0;

    QualityScore {
        width: img.width,
        height: img.height,
        sharpness: sharp,
        aliasing: alias,
        banding: band,
        contrast: cont,
        colorfulness: color,
        blockiness: block,
        detail: det,
        composite,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(w: u32, h: u32, v: u8) -> Rgb8 {
        Rgb8::new(w, h, vec![v; (w * h * 3) as usize])
    }

    fn checker(w: u32, h: u32, cell: u32) -> Rgb8 {
        let mut data = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let v = if ((x / cell) + (y / cell)) % 2 == 0 {
                    0
                } else {
                    255
                };
                data.extend_from_slice(&[v, v, v]);
            }
        }
        Rgb8::new(w, h, data)
    }

    #[test]
    fn plano_no_tiene_nitidez_ni_contraste() {
        let s = score(&flat(32, 32, 128));
        assert_eq!(s.sharpness, 0.0);
        assert_eq!(s.contrast, 0.0);
        assert_eq!(s.aliasing, 0.0);
        assert_eq!(s.detail, 0.0);
    }

    #[test]
    fn tablero_tiene_mas_nitidez_que_plano() {
        let plano = score(&flat(64, 64, 128));
        let tablero = score(&checker(64, 64, 8));
        assert!(
            tablero.sharpness > plano.sharpness,
            "{} vs {}",
            tablero.sharpness,
            plano.sharpness
        );
    }

    #[test]
    fn tablero_tiene_mas_contraste_y_detalle() {
        let plano = score(&flat(64, 64, 128));
        let tablero = score(&checker(64, 64, 8));
        assert!(tablero.contrast > plano.contrast);
        assert!(tablero.detail > plano.detail);
    }

    #[test]
    fn imagen_en_color_puntua_mas_colorido_que_gris() {
        let gris = flat(32, 32, 128);
        let mut data = Vec::new();
        for _ in 0..(32 * 32) {
            data.extend_from_slice(&[220, 40, 60]);
        }
        let color = Rgb8::new(32, 32, data);
        assert!(colorfulness(&color) > colorfulness(&gris));
    }

    #[test]
    fn degradado_suave_no_dispara_el_banding() {
        let mut data = Vec::new();
        for y in 0..64u32 {
            for x in 0..64u32 {
                let v = ((x + y) as f64 / 126.0 * 255.0) as u8;
                data.extend_from_slice(&[v, v, v]);
            }
        }
        let s = score(&Rgb8::new(64, 64, data));
        assert!(s.banding < 0.5, "banding={}", s.banding);
    }

    #[test]
    fn compuesto_queda_en_rango() {
        for img in [flat(32, 32, 0), flat(32, 32, 255), checker(64, 64, 4)] {
            let s = score(&img);
            assert!((0.0..=100.0).contains(&s.composite), "{}", s.composite);
        }
    }

    #[test]
    fn imagenes_pequenas_no_panican() {
        let s = score(&flat(2, 2, 100));
        assert_eq!(s.width, 2);
        assert!(s.composite.is_finite());
    }
}
