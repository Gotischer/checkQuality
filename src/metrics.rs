//! Metricas objetivas de calidad grafica entre dos imagenes RGB8 del mismo tamano.

use crate::color::{delta_e76, luma};
use rayon::prelude::*;
use serde::Serialize;

/// Imagen RGB8 en memoria.
#[derive(Clone, Debug)]
pub struct Rgb8 {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Rgb8 {
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Self {
        assert_eq!(
            data.len(),
            (width as usize) * (height as usize) * 3,
            "el buffer no coincide con las dimensiones"
        );
        Self {
            width,
            height,
            data,
        }
    }

    #[inline]
    pub fn pixel(&self, x: u32, y: u32) -> (u8, u8, u8) {
        let i = ((y as usize) * (self.width as usize) + (x as usize)) * 3;
        (self.data[i], self.data[i + 1], self.data[i + 2])
    }

    pub fn pixels(&self) -> usize {
        (self.width as usize) * (self.height as usize)
    }
}

/// Resultado completo de comparar dos imagenes.
#[derive(Debug, Clone, Serialize)]
pub struct ImageMetrics {
    pub width: u32,
    pub height: u32,
    pub pixels: usize,
    pub mae: f64,
    pub rmse: f64,
    /// `None` cuando las imagenes son identicas y el PSNR es infinito.
    pub psnr_db: Option<f64>,
    pub ssim: f64,
    pub delta_e_mean: f64,
    pub delta_e_p95: f64,
    pub changed_ratio: f64,
    pub changed_threshold: u8,
    pub worst_block: Option<WorstBlock>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorstBlock {
    pub x: u32,
    pub y: u32,
    pub size: u32,
    pub mae: f64,
}

/// Error absoluto medio sobre los tres canales, en niveles de 8 bits.
pub fn mae(a: &Rgb8, b: &Rgb8) -> f64 {
    let sum: u64 = a
        .data
        .par_iter()
        .zip(b.data.par_iter())
        .map(|(x, y)| x.abs_diff(*y) as u64)
        .sum();
    sum as f64 / a.data.len() as f64
}

/// Raiz del error cuadratico medio sobre los tres canales.
pub fn rmse(a: &Rgb8, b: &Rgb8) -> f64 {
    let sum: f64 = a
        .data
        .par_iter()
        .zip(b.data.par_iter())
        .map(|(x, y)| {
            let d = *x as f64 - *y as f64;
            d * d
        })
        .sum();
    (sum / a.data.len() as f64).sqrt()
}

/// PSNR en dB. `f64::INFINITY` cuando las imagenes son identicas.
pub fn psnr(a: &Rgb8, b: &Rgb8) -> f64 {
    let mse = {
        let sum: f64 = a
            .data
            .par_iter()
            .zip(b.data.par_iter())
            .map(|(x, y)| {
                let d = *x as f64 - *y as f64;
                d * d
            })
            .sum();
        sum / a.data.len() as f64
    };
    if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0f64 * 255.0 / mse).log10()
    }
}

/// SSIM de un bloque del mapa.
#[derive(Debug, Clone, Serialize)]
pub struct SsimBlock {
    pub x: u32,
    pub y: u32,
    pub size: u32,
    pub ssim: f64,
}

/// Mapa SSIM por bloques, util para localizar la region degradada.
pub fn ssim_map(a: &Rgb8, b: &Rgb8, block: u32) -> Vec<SsimBlock> {
    let block = block.max(1);
    let cols = a.width.div_ceil(block);
    let rows = a.height.div_ceil(block);
    let c1 = (0.01 * 255.0f64).powi(2);
    let c2 = (0.03 * 255.0f64).powi(2);

    let mut out = Vec::with_capacity((cols * rows) as usize);
    for by in 0..rows {
        for bx in 0..cols {
            let x0 = bx * block;
            let y0 = by * block;
            let x1 = (x0 + block).min(a.width);
            let y1 = (y0 + block).min(a.height);
            let n = ((x1 - x0) * (y1 - y0)) as f64;
            if n == 0.0 {
                continue;
            }
            let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for y in y0..y1 {
                for x in x0..x1 {
                    let pa = a.pixel(x, y);
                    let pb = b.pixel(x, y);
                    let va = luma(pa.0, pa.1, pa.2);
                    let vb = luma(pb.0, pb.1, pb.2);
                    sa += va;
                    sb += vb;
                    saa += va * va;
                    sbb += vb * vb;
                    sab += va * vb;
                }
            }
            let ma = sa / n;
            let mb = sb / n;
            let va = saa / n - ma * ma;
            let vb = sbb / n - mb * mb;
            let cov = sab / n - ma * mb;
            let s = ((2.0 * ma * mb + c1) * (2.0 * cov + c2))
                / ((ma * ma + mb * mb + c1) * (va + vb + c2));
            out.push(SsimBlock {
                x: x0,
                y: y0,
                size: block,
                ssim: s,
            });
        }
    }
    out
}

/// SSIM medio calculado una sola vez sobre el mapa.
pub fn ssim_mean(a: &Rgb8, b: &Rgb8) -> f64 {
    let map = ssim_map(a, b, 8);
    if map.is_empty() {
        return 1.0;
    }
    map.iter().map(|v| v.ssim).sum::<f64>() / map.len() as f64
}

/// Porcentaje de pixeles cuyo canal mas cambiado supera `threshold`.
pub fn changed_ratio(a: &Rgb8, b: &Rgb8, threshold: u8) -> f64 {
    let changed = (0..a.pixels())
        .into_par_iter()
        .filter(|i| {
            let i = *i * 3;
            let d = (0..3)
                .map(|c| a.data[i + c].abs_diff(b.data[i + c]))
                .max()
                .unwrap_or(0);
            d > threshold
        })
        .count();
    changed as f64 / a.pixels().max(1) as f64
}

/// Delta E CIE76 medio y percentil 95.
pub fn delta_e_stats(a: &Rgb8, b: &Rgb8) -> (f64, f64) {
    let mut values: Vec<f64> = (0..a.pixels())
        .into_par_iter()
        .map(|i| {
            let x = i as u32 % a.width;
            let y = i as u32 / a.width;
            delta_e76(a.pixel(x, y), b.pixel(x, y))
        })
        .collect();
    if values.is_empty() {
        return (0.0, 0.0);
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    values.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((values.len() as f64 - 1.0) * 0.95).round() as usize;
    (mean, values[idx])
}

/// Bloque de 16x16 con mayor error absoluto medio.
pub fn worst_block(a: &Rgb8, b: &Rgb8, block: u32) -> Option<WorstBlock> {
    let block = block.max(1);
    let cols = a.width.div_ceil(block);
    let rows = a.height.div_ceil(block);
    let mut best: Option<WorstBlock> = None;
    for by in 0..rows {
        for bx in 0..cols {
            let x0 = bx * block;
            let y0 = by * block;
            let x1 = (x0 + block).min(a.width);
            let y1 = (y0 + block).min(a.height);
            let mut sum = 0u64;
            let mut n = 0u64;
            for y in y0..y1 {
                for x in x0..x1 {
                    let pa = a.pixel(x, y);
                    let pb = b.pixel(x, y);
                    sum += pa.0.abs_diff(pb.0) as u64
                        + pa.1.abs_diff(pb.1) as u64
                        + pa.2.abs_diff(pb.2) as u64;
                    n += 3;
                }
            }
            if n == 0 {
                continue;
            }
            let m = sum as f64 / n as f64;
            if best.as_ref().map(|w| m > w.mae).unwrap_or(true) {
                best = Some(WorstBlock {
                    x: x0,
                    y: y0,
                    size: block,
                    mae: m,
                });
            }
        }
    }
    best
}

/// Compara dos imagenes y devuelve todas las metricas.
pub fn compare(a: &Rgb8, b: &Rgb8, threshold: u8) -> Result<ImageMetrics, String> {
    if a.width != b.width || a.height != b.height {
        return Err(format!(
            "dimensiones distintas: {}x{} frente a {}x{}",
            a.width, a.height, b.width, b.height
        ));
    }
    let (de_mean, de_p95) = delta_e_stats(a, b);
    let p = psnr(a, b);
    Ok(ImageMetrics {
        width: a.width,
        height: a.height,
        pixels: a.pixels(),
        mae: mae(a, b),
        rmse: rmse(a, b),
        psnr_db: if p.is_finite() { Some(p) } else { None },
        ssim: ssim_mean(a, b),
        delta_e_mean: de_mean,
        delta_e_p95: de_p95,
        changed_ratio: changed_ratio(a, b, threshold),
        changed_threshold: threshold,
        worst_block: worst_block(a, b, 16),
    })
}
