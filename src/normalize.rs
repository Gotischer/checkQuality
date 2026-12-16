//! Normalizacion de tamano por promedio de area, para comparar capturas de
//! distinta resolucion sin introducir sesgo de filtro.

use crate::metrics::Rgb8;

/// Reduce o amplia `img` a `width` x `height` promediando el area de origen.
///
/// Cada pixel de salida cubre una caja en la imagen de origen y toma la media de
/// los pixeles que caen dentro, ponderada por la fraccion de solape. Es el mismo
/// criterio en reduccion y en ampliacion, asi que no favorece a ninguno de los
/// dos lados de una comparacion.
pub fn resize_area(img: &Rgb8, width: u32, height: u32) -> Result<Rgb8, String> {
    if width == 0 || height == 0 {
        return Err("el tamano destino no puede ser cero".to_string());
    }
    if img.width == 0 || img.height == 0 {
        return Err("la imagen de origen esta vacia".to_string());
    }
    if img.width == width && img.height == height {
        return Ok(img.clone());
    }

    let sx = img.width as f64 / width as f64;
    let sy = img.height as f64 / height as f64;
    let mut out = vec![0u8; (width as usize) * (height as usize) * 3];

    for dy in 0..height {
        let y0 = dy as f64 * sy;
        let y1 = y0 + sy;
        let iy0 = y0.floor() as u32;
        let iy1 = (y1.ceil() as u32).min(img.height);
        for dx in 0..width {
            let x0 = dx as f64 * sx;
            let x1 = x0 + sx;
            let ix0 = x0.floor() as u32;
            let ix1 = (x1.ceil() as u32).min(img.width);

            let mut acc = [0.0f64; 3];
            let mut weight = 0.0f64;
            for sy_i in iy0..iy1 {
                let wy = (y1.min((sy_i + 1) as f64) - y0.max(sy_i as f64)).max(0.0);
                if wy == 0.0 {
                    continue;
                }
                for sx_i in ix0..ix1 {
                    let wx = (x1.min((sx_i + 1) as f64) - x0.max(sx_i as f64)).max(0.0);
                    if wx == 0.0 {
                        continue;
                    }
                    let w = wx * wy;
                    let p = img.pixel(sx_i, sy_i);
                    acc[0] += p.0 as f64 * w;
                    acc[1] += p.1 as f64 * w;
                    acc[2] += p.2 as f64 * w;
                    weight += w;
                }
            }
            let i = ((dy as usize) * (width as usize) + dx as usize) * 3;
            if weight > 0.0 {
                for c in 0..3 {
                    out[i + c] = (acc[c] / weight).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    Ok(Rgb8::new(width, height, out))
}

/// Lleva las dos imagenes al mismo tamano. Si ya coinciden, no toca nada.
///
/// El destino es el menor de los dos lados en cada eje, para no inventar detalle
/// que ninguna de las dos capturas tiene.
pub fn to_common_size(a: &Rgb8, b: &Rgb8) -> Result<(Rgb8, Rgb8), String> {
    if a.width == b.width && a.height == b.height {
        return Ok((a.clone(), b.clone()));
    }
    let width = a.width.min(b.width);
    let height = a.height.min(b.height);
    Ok((
        resize_area(a, width, height)?,
        resize_area(b, width, height)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(w: u32, h: u32, v: u8) -> Rgb8 {
        Rgb8::new(w, h, vec![v; (w * h * 3) as usize])
    }

    #[test]
    fn mismo_tamano_devuelve_copia_identica() {
        let img = flat(8, 6, 42);
        let out = resize_area(&img, 8, 6).unwrap();
        assert_eq!(out.data, img.data);
    }

    #[test]
    fn color_plano_se_conserva_al_reducir() {
        let img = flat(64, 48, 137);
        let out = resize_area(&img, 16, 12).unwrap();
        assert_eq!((out.width, out.height), (16, 12));
        assert!(
            out.data.iter().all(|v| *v == 137),
            "el plano debe seguir plano"
        );
    }

    #[test]
    fn color_plano_se_conserva_al_ampliar() {
        let img = flat(4, 3, 200);
        let out = resize_area(&img, 16, 12).unwrap();
        assert!(out.data.iter().all(|v| *v == 200));
    }

    #[test]
    fn tablero_2x2_promedia_a_gris() {
        let mut data = Vec::new();
        for y in 0..2u32 {
            for x in 0..2u32 {
                let v = if (x + y) % 2 == 0 { 0 } else { 200 };
                data.extend_from_slice(&[v, v, v]);
            }
        }
        let img = Rgb8::new(2, 2, data);
        let out = resize_area(&img, 1, 1).unwrap();
        assert_eq!(out.pixel(0, 0), (100, 100, 100));
    }

    #[test]
    fn reduccion_a_la_mitad_promedia_bloques_2x2() {
        let mut data = Vec::new();
        for _ in 0..4 {
            data.extend_from_slice(&[10, 20, 30]);
        }
        for _ in 0..4 {
            data.extend_from_slice(&[110, 120, 130]);
        }
        let img = Rgb8::new(4, 2, data);
        let out = resize_area(&img, 2, 1).unwrap();
        assert_eq!(out.pixel(0, 0), (60, 70, 80));
        assert_eq!(out.pixel(1, 0), (60, 70, 80));
    }

    #[test]
    fn tamano_cero_es_error() {
        let img = flat(4, 4, 0);
        assert!(resize_area(&img, 0, 4).is_err());
        assert!(resize_area(&img, 4, 0).is_err());
    }

    #[test]
    fn tamano_comun_usa_el_menor_en_cada_eje() {
        let a = flat(1920, 1080, 10);
        let b = flat(960, 540, 10);
        let (ra, rb) = to_common_size(&a, &b).unwrap();
        assert_eq!((ra.width, ra.height), (960, 540));
        assert_eq!((rb.width, rb.height), (960, 540));
        assert_eq!(ra.data, rb.data);
    }

    #[test]
    fn tamano_comun_no_toca_imagenes_iguales() {
        let a = flat(32, 32, 5);
        let b = flat(32, 32, 5);
        let (ra, rb) = to_common_size(&a, &b).unwrap();
        assert_eq!(ra.data, a.data);
        assert_eq!(rb.data, b.data);
    }
}
