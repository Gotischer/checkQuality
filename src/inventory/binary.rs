//! Senales graficas dentro de un binario sin codigo fuente (modo kelvaroq).

use std::path::Path;

/// Tokens que delatan codigo o recursos de render en un PE.
const SIGNALS: &[&str] = &[
    "shader-replace",
    ".hlsl",
    ".cso",
    "ps_6_",
    "vs_6_",
    "cs_6_",
    "gs_6_",
    "hs_6_",
    "ds_6_",
    "dxil",
    "dxbc",
    "d3d12",
    "dlss",
    "nvngx",
    "streamline",
    "fidelityfx",
    "raytracing",
    "ray tracing",
    "variable rate shading",
    "hdr",
];

/// Extrae cadenas ASCII y UTF-16LE imprimibles de al menos `min` caracteres.
pub fn extract_strings(bytes: &[u8], min: usize) -> Vec<String> {
    let mut out = Vec::new();

    let mut current = String::new();
    for &b in bytes {
        if (0x20..0x7f).contains(&b) {
            current.push(b as char);
        } else {
            flush(&mut out, &mut current, min);
        }
    }
    flush(&mut out, &mut current, min);

    for offset in 0..2 {
        let mut wide = String::new();
        let mut i = offset;
        while i + 1 < bytes.len() {
            let (lo, hi) = (bytes[i], bytes[i + 1]);
            if hi == 0 && (0x20..0x7f).contains(&lo) {
                wide.push(lo as char);
            } else {
                flush(&mut out, &mut wide, min);
            }
            i += 2;
        }
        flush(&mut out, &mut wide, min);
    }
    out
}

fn flush(out: &mut Vec<String>, current: &mut String, min: usize) {
    if current.len() >= min {
        out.push(std::mem::take(current));
    } else {
        current.clear();
    }
}

fn contains_token(haystack: &str, token: &str) -> bool {
    let hay = haystack.to_ascii_lowercase();
    let needle = token.to_ascii_lowercase();
    let mut start = 0;
    while let Some(pos) = hay[start..].find(&needle) {
        let abs = start + pos;
        let before_ok = abs == 0 || !hay.as_bytes()[abs - 1].is_ascii_alphanumeric();
        let after = abs + needle.len();
        let after_ok = needle.ends_with('_')
            || after >= hay.len()
            || !hay.as_bytes()[after].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

/// Cuenta ocurrencias de senales graficas y devuelve los tokens encontrados.
pub fn shader_signals(path: &Path) -> Result<(usize, Vec<String>), String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?;
    Ok(signals_from_bytes(&bytes))
}

/// Version pura, testeable sin tocar el disco.
pub fn signals_from_bytes(bytes: &[u8]) -> (usize, Vec<String>) {
    let strings = extract_strings(bytes, 4);
    let mut hits = 0usize;
    let mut found: Vec<String> = Vec::new();
    for s in &strings {
        for token in SIGNALS {
            if contains_token(s, token) {
                hits += 1;
                if !found.iter().any(|f| f == token) {
                    found.push((*token).to_string());
                }
            }
        }
    }
    found.sort();
    (hits, found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extrae_ascii_y_utf16() {
        let mut bytes = b"MZ\x00\x00shader-replace\x00".to_vec();
        for c in "dxil".encode_utf16() {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
        let strings = extract_strings(&bytes, 4);
        assert!(strings.iter().any(|s| s == "shader-replace"));
        // El nulo final del ASCII es tambien el byte alto de la 'e': el escaner
        // wide puede unir ambos tramos, por eso se comprueba contencion.
        assert!(
            strings.iter().any(|s| s.contains("dxil")),
            "cadenas: {strings:?}"
        );
    }

    #[test]
    fn detecta_senales_y_no_confunde_subcadenas() {
        let bytes = b"ps_6_0 shader-replace dlss hdrx".to_vec();
        let (hits, tokens) = signals_from_bytes(&bytes);
        assert!(hits >= 3, "hits={hits}");
        assert!(tokens.contains(&"ps_6_".to_string()));
        assert!(tokens.contains(&"shader-replace".to_string()));
        assert!(tokens.contains(&"dlss".to_string()));
        assert!(!tokens.contains(&"hdr".to_string()), "hdrx no es hdr");
    }

    #[test]
    fn binario_sin_senales_da_cero() {
        let (hits, tokens) = signals_from_bytes(b"hello world nothing here");
        assert_eq!(hits, 0);
        assert!(tokens.is_empty());
    }
}
