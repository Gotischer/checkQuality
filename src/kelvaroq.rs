//! Integracion opcional con kelvaroq a traves de su servidor MCP.
//!
//! Nada de este modulo es obligatorio: sin `kelvaroq-cli.exe` la herramienta
//! sigue funcionando con PNG locales mediante `gfxcompare compare`.

use crate::mcp::{Process, ToolResult};
use crate::metrics::Rgb8;
use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Ancho maximo que admite `get_shot`.
pub const MAX_WIDTH_LIMIT: u32 = 1568;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ShotInfo {
    pub name: String,
    pub zone: Option<u32>,
    pub hour: Option<u32>,
    pub point: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// Localiza `kelvaroq-cli.exe`: ruta explicita, `KELVAROQ_CLI`, `KELVAROQ_HOME`
/// o una instalacion conocida.
pub fn find_cli(explicit: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(path) = explicit {
        return if path.is_file() {
            Ok(path.to_path_buf())
        } else {
            Err(format!("{} no existe", path.display()))
        };
    }
    if let Some(value) = std::env::var_os("KELVAROQ_CLI") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Ok(path);
        }
    }
    if let Some(home) = std::env::var_os("KELVAROQ_HOME") {
        let path = PathBuf::from(home).join("kelvaroq-cli.exe");
        if path.is_file() {
            return Ok(path);
        }
    }
    for candidate in candidates() {
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(missing_cli_message())
}

/// Mensaje de error cuando no hay CLI, con la alternativa local.
pub fn missing_cli_message() -> String {
    "no se encontro kelvaroq-cli.exe: pasa --cli, define KELVAROQ_CLI o \
     KELVAROQ_HOME, o usa 'gfxcompare compare' con capturas PNG locales"
        .to_string()
}

/// Instalaciones conocidas de kelvaroq, en orden de preferencia.
pub fn candidates() -> Vec<PathBuf> {
    [
        r"C:\Program Files\Kelvaroq\kelvaroq-cli.exe",
        r"C:\Program Files (x86)\Kelvaroq\kelvaroq-cli.exe",
        r"H:\Kelvaroq\kelvaroq-cli.exe",
    ]
    .iter()
    .map(PathBuf::from)
    .collect()
}

/// Decodifica una imagen en base64 (JPEG o PNG) a RGB8.
pub fn decode_image_b64(data: &str) -> Result<Rgb8, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|e| format!("base64 invalido: {e}"))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("imagen ilegible: {e}"))?
        .to_rgb8();
    let (width, height) = img.dimensions();
    Ok(Rgb8::new(width, height, img.into_raw()))
}

fn shots_from_value(value: &Value) -> Result<Vec<ShotInfo>, String> {
    let array = match value {
        Value::Array(items) => items.clone(),
        Value::Object(map) => map
            .get("items")
            .or_else(|| map.get("shots"))
            .and_then(|v| v.as_array())
            .cloned()
            .ok_or_else(|| "list_shots no trae la clave 'items'".to_string())?,
        _ => return Err("list_shots devolvio una forma inesperada".to_string()),
    };
    Ok(array
        .iter()
        .filter_map(|item| {
            let name = item.get("name").and_then(|v| v.as_str())?.to_string();
            Some(ShotInfo {
                name,
                zone: item.get("zone").and_then(|v| v.as_u64()).map(|v| v as u32),
                hour: item.get("hour").and_then(|v| v.as_u64()).map(|v| v as u32),
                point: item.get("point").and_then(|v| v.as_u64()).map(|v| v as u32),
                width: item.get("width").and_then(|v| v.as_u64()).map(|v| v as u32),
                height: item
                    .get("height")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u32),
            })
        })
        .collect())
}

fn shots_from_text(text: &str) -> Result<Vec<ShotInfo>, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|e| format!("list_shots no devolvio JSON: {e}"))?;
    shots_from_value(&value)
}

/// Capturas de una corrida.
pub fn list_shots(process: &mut Process, run: &str) -> Result<Vec<ShotInfo>, String> {
    let result: ToolResult = process
        .session
        .call_tool("list_shots", json!({ "id": run }))?
        .into_result()?;
    match result.structured {
        Some(value) => shots_from_value(&value),
        None => shots_from_text(&result.text()),
    }
}

/// Una captura como RGB8.
pub fn get_shot(
    process: &mut Process,
    run: &str,
    name: &str,
    max_width: u32,
) -> Result<Rgb8, String> {
    let width = max_width.clamp(160, MAX_WIDTH_LIMIT);
    let result = process
        .session
        .call_tool(
            "get_shot",
            json!({ "id": run, "name": name, "max_width": width }),
        )?
        .into_result()?;
    let (_, data) = result
        .first_image()
        .ok_or_else(|| format!("get_shot no devolvio imagen para {name}"))?;
    decode_image_b64(data)
}

/// Nombres presentes en las dos corridas, en orden alfabetico.
pub fn paired_names(a: &[ShotInfo], b: &[ShotInfo]) -> Vec<String> {
    let mut names: Vec<String> = a
        .iter()
        .filter(|s| b.iter().any(|o| o.name == s.name))
        .map(|s| s.name.clone())
        .collect();
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_rechaza_base64_invalido() {
        let err = decode_image_b64("no es base64 !!").unwrap_err();
        assert!(err.contains("base64 invalido"), "{err}");
    }

    #[test]
    fn decode_rechaza_bytes_que_no_son_imagen() {
        let data = base64::engine::general_purpose::STANDARD.encode(b"no soy una imagen");
        let err = decode_image_b64(&data).unwrap_err();
        assert!(err.contains("imagen ilegible"), "{err}");
    }

    #[test]
    fn decode_acepta_un_png_real() {
        let img = image::RgbImage::from_raw(2, 2, vec![10u8; 12]).unwrap();
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        let data = base64::engine::general_purpose::STANDARD.encode(buf.into_inner());
        let rgb = decode_image_b64(&data).unwrap();
        assert_eq!((rgb.width, rgb.height), (2, 2));
        assert_eq!(rgb.pixel(0, 0), (10, 10, 10));
    }

    #[test]
    fn shots_se_leen_de_array_items_o_shots() {
        let array = r#"[{"name":"z1h0p0","zone":1,"hour":0,"point":0}]"#;
        let items = r#"{"items":[{"name":"z2h1p3","zone":2,"hour":1,"point":3,"width":1920,"height":1080}],"result":{"shots":1}}"#;
        let legacy = r#"{"shots":[{"name":"z3h2p1","zone":3}]}"#;
        assert_eq!(shots_from_text(array).unwrap()[0].name, "z1h0p0");
        let from_items = shots_from_text(items).unwrap();
        assert_eq!(from_items[0].zone, Some(2));
        assert_eq!(from_items[0].point, Some(3));
        assert_eq!(from_items[0].width, Some(1920));
        assert_eq!(from_items[0].height, Some(1080));
        assert_eq!(shots_from_text(legacy).unwrap()[0].name, "z3h2p1");
    }

    #[test]
    fn shots_rechaza_forma_inesperada() {
        assert!(shots_from_text("42").is_err());
        assert!(shots_from_text(r#"{"otra":[]}"#).is_err());
        assert!(shots_from_text("no json").is_err());
    }

    #[test]
    fn empareja_por_nombre_y_ordena() {
        let shot = |name: &str| ShotInfo {
            name: name.to_string(),
            zone: None,
            hour: None,
            point: None,
            width: None,
            height: None,
        };
        let a = vec![shot("b"), shot("a"), shot("solo_a")];
        let b = vec![shot("a"), shot("b"), shot("solo_b")];
        assert_eq!(paired_names(&a, &b), vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn cli_inexistente_da_error_que_menciona_la_alternativa() {
        let err = find_cli(Some(Path::new("no_existe_kelvaroq_cli.exe"))).unwrap_err();
        assert!(err.contains("no existe"), "{err}");
    }

    #[test]
    fn el_mensaje_sin_cli_ofrece_la_ruta_local() {
        let msg = missing_cli_message();
        assert!(msg.contains("gfxcompare compare"), "{msg}");
        assert!(msg.contains("KELVAROQ_CLI"), "{msg}");
    }

    #[test]
    fn las_instalaciones_conocidas_incluyen_h_kelvaroq() {
        let found = candidates();
        assert!(
            found
                .iter()
                .any(|p| p.ends_with("H:/Kelvaroq/kelvaroq-cli.exe")
                    || p.ends_with(r"H:\Kelvaroq\kelvaroq-cli.exe")),
            "{found:?}"
        );
        assert!(found
            .iter()
            .any(|p| p.to_string_lossy().contains("Program Files")));
    }
}
