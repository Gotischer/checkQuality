//! Pruebas doradas: valores analiticamente conocidos de cada metrica.

use gfxcompare::metrics::{compare, mae, psnr, rmse, ssim_mean, Rgb8};

fn flat(w: u32, h: u32, v: u8) -> Rgb8 {
    Rgb8::new(w, h, vec![v; (w * h * 3) as usize])
}

#[test]
fn identicas_dan_metricas_perfectas() {
    let a = flat(32, 32, 77);
    assert_eq!(mae(&a, &a), 0.0);
    assert_eq!(rmse(&a, &a), 0.0);
    assert!(psnr(&a, &a).is_infinite());
    assert!((ssim_mean(&a, &a) - 1.0).abs() < 1e-9);
}

#[test]
fn desplazamiento_constante_tiene_mae_exacto() {
    let a = flat(16, 16, 100);
    let b = flat(16, 16, 110);
    assert!((mae(&a, &b) - 10.0).abs() < 1e-9);
    assert!((rmse(&a, &b) - 10.0).abs() < 1e-9);
    let expected = 20.0 * (255.0f64 / 10.0).log10();
    assert!((psnr(&a, &b) - expected).abs() < 1e-9, "{}", psnr(&a, &b));
}

#[test]
fn negro_contra_blanco_da_psnr_de_cero_db() {
    let a = flat(8, 8, 0);
    let b = flat(8, 8, 255);
    assert!((psnr(&a, &b) - 0.0).abs() < 1e-9);
    assert!((mae(&a, &b) - 255.0).abs() < 1e-9);
}

#[test]
fn contraste_invertido_baja_el_ssim() {
    let mut data = Vec::new();
    for y in 0..32u32 {
        for x in 0..32u32 {
            let v = if (x / 4 + y / 4) % 2 == 0 { 20 } else { 235 };
            data.extend_from_slice(&[v, v, v]);
        }
    }
    let a = Rgb8::new(32, 32, data);
    let mut inverted = a.data.clone();
    for chunk in inverted.chunks_mut(3) {
        let v = 255 - chunk[0];
        chunk[0] = v;
        chunk[1] = v;
        chunk[2] = v;
    }
    let b = Rgb8::new(32, 32, inverted);
    let s = ssim_mean(&a, &b);
    assert!(s < 0.2, "ssim invertido = {s}");
}

#[test]
fn compare_reporta_bloque_peor_y_ratio() {
    let a = flat(32, 32, 50);
    let mut data = a.data.clone();
    for y in 0..16u32 {
        for x in 0..16u32 {
            let i = ((y as usize) * 32 + x as usize) * 3;
            data[i] = 250;
            data[i + 1] = 250;
            data[i + 2] = 250;
        }
    }
    let b = Rgb8::new(32, 32, data);
    let m = compare(&a, &b, 2).unwrap();
    assert!((m.changed_ratio - 0.25).abs() < 1e-9, "{}", m.changed_ratio);
    let worst = m.worst_block.expect("debe haber bloque peor");
    assert!(
        worst.x < 16 && worst.y < 16,
        "bloque en ({}, {})",
        worst.x,
        worst.y
    );
    assert!(m.delta_e_mean > 0.0);
    assert!(m.delta_e_p95 >= m.delta_e_mean);
}

#[test]
fn compare_rechaza_tamanos_distintos() {
    let a = flat(8, 8, 0);
    let b = flat(8, 9, 0);
    assert!(compare(&a, &b, 2).is_err());
}
