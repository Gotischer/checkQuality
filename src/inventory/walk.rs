//! Recorrido de directorios y huellas SHA-256.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const SKIP_DIRS: &[&str] = &[
    "target",
    ".git",
    "node_modules",
    "__pycache__",
    ".abacusai",
    "build",
    "out",
    "dist",
];

/// Recolecta archivos de forma recursiva, saltando directorios de build.
pub fn collect_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir)
            .map_err(|e| format!("no se pudo leer {}: {e}", dir.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("entrada ilegible en {}: {e}", dir.display()))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .map_err(|e| format!("tipo ilegible en {}: {e}", path.display()))?;
            if file_type.is_dir() {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if SKIP_DIRS.contains(&name.as_str()) {
                    continue;
                }
                stack.push(path);
            } else if file_type.is_file() {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Ruta relativa normalizada con separador `/`.
pub fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/")
}

/// SHA-256 y tamano de un archivo.
pub fn hash_file(path: &Path) -> Result<(String, u64), String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok((format!("{:x}", hasher.finalize()), bytes.len() as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_es_estable_y_distingue_contenido() {
        let dir = std::env::temp_dir().join("gfxcompare_hash_test");
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        std::fs::write(&a, b"hola").unwrap();
        std::fs::write(&b, b"hola").unwrap();
        let (ha, sa) = hash_file(&a).unwrap();
        let (hb, _) = hash_file(&b).unwrap();
        assert_eq!(ha, hb);
        assert_eq!(sa, 4);
        std::fs::write(&b, b"adios").unwrap();
        let (hb2, _) = hash_file(&b).unwrap();
        assert_ne!(ha, hb2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn collect_salta_target() {
        let dir = std::env::temp_dir().join("gfxcompare_walk_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("target/basura.hlsl"), b"x").unwrap();
        std::fs::write(dir.join("src/real.hlsl"), b"y").unwrap();
        let files = collect_files(&dir).unwrap();
        let names: Vec<String> = files.iter().map(|f| relative(&dir, f)).collect();
        assert_eq!(names, vec!["src/real.hlsl".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
