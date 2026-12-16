//! Deteccion de pantallas de carga, menus y tarjetas de titulo.
//!
//! `LARP_CAPTURE_WORLD` ancla la captura al primer frame de 500 dibujos o mas,
//! pero antes de ese ancla guarda uno de cada 16 frames: menus, logos y barras
//! de carga. Puntuarlos como si fueran mundo hunde el indice de un proyecto sin
//! que su render tenga nada que ver. Este modulo los reconoce para descartarlos.

use crate::color::luma;
use crate::metrics::Rgb8;
use crate::quality::{self, QualityScore};
use rayon::prelude::*;
use serde::Serialize;

/// Veredicto sobre un frame suelto.
#[derive(Debug, Clone, Serialize)]
pub struct FrameVerdict {
    /// Cierto si el frame parece carga, menu o tarjeta de titulo.
    pub loading: bool,
    /// Confianza acumulada 0..1; a partir de 0.5 se descarta.
    pub confidence: f64,
    /// Fraccion de pixeles del color dominante.
    pub uniform_share: f64,
    /// Luminancia media 0..255.
    pub mean_luma: f64,
    /// Motivos que sumaron, en orden de peso.
    pub reasons: Vec<String>,
}

/// Umbral de confianza a partir del cual un frame se descarta.
pub const LOADING_THRESHOLD: f64 = 0.5;

/// Fraccion de pixeles que caen en el color mas frecuente.
///
/// Los canales se agrupan en 16 niveles para que un degradado suave no cuente
/// como fondo uniforme pero un logo sobre negro si.
pub fn uniform_share(img: &Rgb8) -> f64 {
    if img.pixels() == 0 {
        return 1.0;
    }
    let mut hist = vec![0u32; 16 * 16 * 16];
    for i in 0..img.pixels() {
        let x = i as u32 % img.width;
        let y = i as u32 / img.width;
        let (r, g, b) = img.pixel(x, y);
        let idx = ((r >> 4) as usize) << 8 | ((g >> 4) as usize) << 4 | (b >> 4) as usize;
        hist[idx] += 1;
    }
    let top = hist.into_iter().max().unwrap_or(0);
    top as f64 / img.pixels() as f64
}

/// Luminancia media 0..255.
pub fn mean_luma(img: &Rgb8) -> f64 {
    if img.pixels() == 0 {
        return 0.0;
    }
    let sum: f64 = (0..img.pixels())
        .into_par_iter()
        .map(|i| {
            let x = i as u32 % img.width;
            let y = i as u32 / img.width;
            let (r, g, b) = img.pixel(x, y);
            luma(r, g, b)
        })
        .sum();
    sum / img.pixels() as f64
}

/// Clasifica un frame a partir de sus metricas ya calculadas.
pub fn classify(img: &Rgb8, s: &QualityScore) -> FrameVerdict {
    let uniform = uniform_share(img);
    let mean = mean_luma(img);
    let mut confidence = 0.0f64;
    let mut reasons = Vec::new();

    // Una pantalla de carga es plana: poca entropia y pocos bordes a la vez.
    // La entropia sola no basta: un tablero de ajedrez tambien tiene dos tonos.
    if s.detail < 0.40 && s.sharpness < 0.02 {
        confidence += 0.45;
        reasons.push(format!(
            "imagen plana (detalle {:.2}, bordes {:.3})",
            s.detail, s.sharpness
        ));
    } else if s.detail < 0.40 {
        confidence += 0.15;
        reasons.push(format!("detalle bajo ({:.2})", s.detail));
    }
    if s.sharpness < 0.02 {
        confidence += 0.10;
        reasons.push(format!("sin bordes ({:.3})", s.sharpness));
    }
    // Un fondo liso ocupa casi todo el encuadre.
    if uniform > 0.60 {
        confidence += 0.30;
        reasons.push(format!("color dominante {:.0}%", uniform * 100.0));
    }
    if s.contrast < 0.12 {
        confidence += 0.20;
        reasons.push(format!("contraste plano ({:.2})", s.contrast));
    }
    if s.colorfulness < 0.08 {
        confidence += 0.20;
        reasons.push(format!("casi sin color ({:.3})", s.colorfulness));
    }
    // Fundidos a negro y destellos a blanco del arranque.
    if mean < 12.0 {
        confidence += 0.25;
        reasons.push(format!("casi negro (luma {mean:.0})"));
    } else if mean > 245.0 {
        confidence += 0.25;
        reasons.push(format!("casi blanco (luma {mean:.0})"));
    }

    let confidence = confidence.clamp(0.0, 1.0);
    reasons.sort_by_key(|a| std::cmp::Reverse(a.len()));
    FrameVerdict {
        loading: confidence >= LOADING_THRESHOLD,
        confidence,
        uniform_share: uniform,
        mean_luma: mean,
        reasons,
    }
}

/// Puntua y clasifica una imagen en una sola pasada.
pub fn inspect(img: &Rgb8) -> (QualityScore, FrameVerdict) {
    let s = quality::score(img);
    let v = classify(img, &s);
    (s, v)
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
    fn negro_plano_es_pantalla_de_carga() {
        let (_, v) = inspect(&flat(64, 64, 0));
        assert!(v.loading, "confianza {}", v.confidence);
        assert!(v.uniform_share > 0.99);
    }

    #[test]
    fn blanco_plano_es_pantalla_de_carga() {
        let (_, v) = inspect(&flat(64, 64, 255));
        assert!(v.loading);
    }

    #[test]
    fn tablero_de_alto_contraste_no_es_carga() {
        let (_, v) = inspect(&checker(128, 128, 4));
        assert!(
            !v.loading,
            "confianza {} motivos {:?}",
            v.confidence, v.reasons
        );
    }

    #[test]
    fn fondo_uniforme_con_logo_es_carga() {
        // 90% negro y una banda clara: la forma tipica de un logo de arranque.
        let mut data = vec![0u8; (128 * 128 * 3) as usize];
        for y in 56..72u32 {
            for x in 32..96u32 {
                let i = ((y * 128 + x) * 3) as usize;
                data[i] = 240;
                data[i + 1] = 240;
                data[i + 2] = 240;
            }
        }
        let (_, v) = inspect(&Rgb8::new(128, 128, data));
        assert!(
            v.loading,
            "confianza {} motivos {:?}",
            v.confidence, v.reasons
        );
    }

    #[test]
    fn escena_con_detalle_no_se_descarta() {
        // Ruido de color: entropia alta, sin color dominante.
        let mut data = Vec::new();
        let mut seed = 12345u32;
        for _ in 0..(96 * 96) {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            data.extend_from_slice(&[(seed >> 24) as u8, (seed >> 16) as u8, (seed >> 8) as u8]);
        }
        let (_, v) = inspect(&Rgb8::new(96, 96, data));
        assert!(
            !v.loading,
            "confianza {} motivos {:?}",
            v.confidence, v.reasons
        );
    }

    #[test]
    fn uniform_share_de_plano_es_uno() {
        assert!((uniform_share(&flat(16, 16, 77)) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn luma_media_de_plano_es_su_valor() {
        assert!((mean_luma(&flat(8, 8, 200)) - 200.0).abs() < 0.5);
    }

    #[test]
    fn imagen_vacia_no_panican() {
        let img = Rgb8::new(0, 0, Vec::new());
        let (_, v) = inspect(&img);
        assert!(v.loading);
    }
}
