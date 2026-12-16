//! Conversion de color sRGB a CIE Lab (D65) y luminancia relativa.

/// Luminancia perceptual (Rec. 709) de un pixel sRGB de 8 bits.
#[inline]
pub fn luma(r: u8, g: u8, b: u8) -> f64 {
    0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64
}

#[inline]
fn srgb_to_linear(c: f64) -> f64 {
    let c = c / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn lab_f(t: f64) -> f64 {
    const DELTA: f64 = 6.0 / 29.0;
    if t > DELTA * DELTA * DELTA {
        t.cbrt()
    } else {
        t / (3.0 * DELTA * DELTA) + 4.0 / 29.0
    }
}

/// Convierte un pixel sRGB de 8 bits a CIE Lab con iluminante D65.
pub fn srgb_to_lab(r: u8, g: u8, b: u8) -> [f64; 3] {
    let rl = srgb_to_linear(r as f64);
    let gl = srgb_to_linear(g as f64);
    let bl = srgb_to_linear(b as f64);

    let x = 0.412_456_4 * rl + 0.357_576_1 * gl + 0.180_437_5 * bl;
    let y = 0.212_672_9 * rl + 0.715_152_2 * gl + 0.072_175_0 * bl;
    let z = 0.019_333_9 * rl + 0.119_192_0 * gl + 0.950_304_1 * bl;

    let xn = 0.950_47;
    let yn = 1.0;
    let zn = 1.088_83;

    let fx = lab_f(x / xn);
    let fy = lab_f(y / yn);
    let fz = lab_f(z / zn);

    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// Diferencia de color CIE76 entre dos pixeles sRGB.
#[inline]
pub fn delta_e76(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let la = srgb_to_lab(a.0, a.1, a.2);
    let lb = srgb_to_lab(b.0, b.1, b.2);
    let dl = la[0] - lb[0];
    let da = la[1] - lb[1];
    let db = la[2] - lb[2];
    (dl * dl + da * da + db * db).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blanco_es_l_cien() {
        let lab = srgb_to_lab(255, 255, 255);
        assert!((lab[0] - 100.0).abs() < 0.2, "L={}", lab[0]);
        assert!(lab[1].abs() < 0.2 && lab[2].abs() < 0.2);
    }

    #[test]
    fn negro_es_l_cero() {
        let lab = srgb_to_lab(0, 0, 0);
        assert!(lab[0].abs() < 0.01);
    }

    #[test]
    fn delta_e_identico_es_cero() {
        assert_eq!(delta_e76((12, 200, 45), (12, 200, 45)), 0.0);
    }

    #[test]
    fn delta_e_negro_blanco_es_cien() {
        let d = delta_e76((0, 0, 0), (255, 255, 255));
        assert!((d - 100.0).abs() < 0.3, "dE={d}");
    }

    #[test]
    fn luma_verde_pesa_mas_que_azul() {
        assert!(luma(0, 255, 0) > luma(0, 0, 255));
    }
}
