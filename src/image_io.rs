//! Carga y guardado de imagenes PNG como buffers RGB8.

use crate::metrics::Rgb8;
use image::{ImageFormat, ImageReader, RgbImage};
use std::io::Cursor;
use std::path::Path;

/// Carga un PNG (o cualquier formato soportado por la feature `png`) como RGB8.
pub fn load_rgb8(path: &Path) -> Result<Rgb8, String> {
    let img = ImageReader::open(path)
        .map_err(|e| format!("no se pudo abrir {}: {e}", path.display()))?
        .with_guessed_format()
        .map_err(|e| format!("formato desconocido en {}: {e}", path.display()))?
        .decode()
        .map_err(|e| format!("no se pudo decodificar {}: {e}", path.display()))?
        .to_rgb8();
    let (width, height) = img.dimensions();
    Ok(Rgb8::new(width, height, img.into_raw()))
}

/// Guarda un buffer RGB8 como PNG.
pub fn save_rgb8(img: &Rgb8, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("no se pudo crear {}: {e}", parent.display()))?;
        }
    }
    let buf = RgbImage::from_raw(img.width, img.height, img.data.clone())
        .ok_or_else(|| "buffer incompatible con las dimensiones".to_string())?;
    buf.save(path)
        .map_err(|e| format!("no se pudo guardar {}: {e}", path.display()))
}

/// Codifica un buffer RGB8 como PNG en memoria.
pub fn encode_png(img: &Rgb8) -> Result<Vec<u8>, String> {
    let buf = RgbImage::from_raw(img.width, img.height, img.data.clone())
        .ok_or_else(|| "buffer incompatible con las dimensiones".to_string())?;
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(buf)
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|e| format!("no se pudo codificar el PNG: {e}"))?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_y_vuelta_conserva_pixeles() {
        let dir = std::env::temp_dir().join("gfxcompare_io_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("roundtrip.png");
        let img = Rgb8::new(4, 3, (0..36).map(|i| (i * 7) as u8).collect());
        save_rgb8(&img, &path).unwrap();
        let back = load_rgb8(&path).unwrap();
        assert_eq!(back.width, 4);
        assert_eq!(back.height, 3);
        assert_eq!(back.data, img.data);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn encode_png_produce_firma_png() {
        let img = Rgb8::new(3, 2, vec![7u8; 18]);
        let bytes = encode_png(&img).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn archivo_inexistente_da_error_legible() {
        let err = load_rgb8(Path::new("no_existe_12345.png")).unwrap_err();
        assert!(err.contains("no se pudo abrir"), "{err}");
    }
}
