//! Inventario de lo que cada proyecto toca del apartado grafico.

pub mod binary;
pub mod walk;

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// Un shader (o shader compilado) con su huella.
#[derive(Debug, Clone, Serialize)]
pub struct ShaderEntry {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Un ejecutable o biblioteca con las senales graficas que contiene.
#[derive(Debug, Clone, Serialize)]
pub struct BinaryEntry {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    pub shader_hits: usize,
    pub tokens: Vec<String>,
}

/// Un archivo de ajustes graficos.
#[derive(Debug, Clone, Serialize)]
pub struct SettingEntry {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Summary {
    pub shader_count: usize,
    pub shader_bytes: u64,
    pub binary_count: usize,
    pub binary_bytes: u64,
    pub binary_shader_hits: usize,
    pub settings_count: usize,
    pub areas: Vec<String>,
}

/// Inventario completo de un proyecto.
#[derive(Debug, Clone, Serialize)]
pub struct GraphicInventory {
    pub project: String,
    pub root: String,
    pub mode: String,
    pub shaders: Vec<ShaderEntry>,
    pub binaries: Vec<BinaryEntry>,
    pub settings: Vec<SettingEntry>,
    pub summary: Summary,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModifiedShader {
    pub path: String,
    pub sha256_a: String,
    pub sha256_b: String,
    pub bytes_a: u64,
    pub bytes_b: u64,
}

/// Diferencia entre dos inventarios.
#[derive(Debug, Clone, Serialize)]
pub struct InventoryDiff {
    pub a: String,
    pub b: String,
    pub mode_a: String,
    pub mode_b: String,
    pub shaders_only_a: Vec<String>,
    pub shaders_only_b: Vec<String>,
    pub shaders_modified: Vec<ModifiedShader>,
    pub shaders_identical: usize,
    pub binaries_only_a: Vec<String>,
    pub binaries_only_b: Vec<String>,
    pub binaries_modified: Vec<ModifiedShader>,
    pub divergence: f64,
    pub verdict: String,
}

const SHADER_EXT: &[&str] = &[
    "hlsl", "hlsli", "fx", "fxh", "glsl", "vert", "frag", "comp", "cso", "dxil", "dxbc",
];
const BINARY_EXT: &[&str] = &["exe", "dll", "sys"];
const SETTINGS_NAMES: &[&str] = &[
    "settings.ini",
    "options.ini",
    "graphics.json",
    "uw-options.ini",
    "controls.ini",
];

pub fn is_shader(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| SHADER_EXT.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn is_binary(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| BINARY_EXT.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn is_settings(path: &Path) -> bool {
    path.file_name()
        .and_then(|e| e.to_str())
        .map(|e| SETTINGS_NAMES.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Escanea un proyecto y construye su inventario grafico.
pub fn scan(root: &Path, project: &str) -> Result<GraphicInventory, String> {
    if !root.is_dir() {
        return Err(format!("{} no es un directorio", root.display()));
    }
    let files = walk::collect_files(root)?;

    let mut shaders = Vec::new();
    let mut binaries = Vec::new();
    let mut settings = Vec::new();

    for file in &files {
        let rel = walk::relative(root, file);
        if is_shader(file) {
            let (sha256, bytes) = walk::hash_file(file)?;
            shaders.push(ShaderEntry {
                path: rel,
                sha256,
                bytes,
            });
        } else if is_binary(file) {
            let (sha256, bytes) = walk::hash_file(file)?;
            let (shader_hits, tokens) = binary::shader_signals(file)?;
            binaries.push(BinaryEntry {
                path: rel,
                sha256,
                bytes,
                shader_hits,
                tokens,
            });
        } else if is_settings(file) {
            let (sha256, bytes) = walk::hash_file(file)?;
            settings.push(SettingEntry {
                path: rel,
                sha256,
                bytes,
            });
        }
    }

    shaders.sort_by(|a, b| a.path.cmp(&b.path));
    binaries.sort_by(|a, b| a.path.cmp(&b.path));
    settings.sort_by(|a, b| a.path.cmp(&b.path));

    let mode = match (shaders.is_empty(), binaries.is_empty()) {
        (false, false) => "mixed",
        (false, true) => "source",
        (true, false) => "binary",
        (true, true) => "empty",
    };

    let summary = Summary {
        shader_count: shaders.len(),
        shader_bytes: shaders.iter().map(|s| s.bytes).sum(),
        binary_count: binaries.len(),
        binary_bytes: binaries.iter().map(|b| b.bytes).sum(),
        binary_shader_hits: binaries.iter().map(|b| b.shader_hits).sum(),
        settings_count: settings.len(),
        areas: detect_areas(root),
    };

    Ok(GraphicInventory {
        project: project.to_string(),
        root: root.display().to_string(),
        mode: mode.to_string(),
        shaders,
        binaries,
        settings,
        summary,
    })
}

/// Areas graficas reconocidas por la estructura del repositorio.
fn detect_areas(root: &Path) -> Vec<String> {
    let mut areas = Vec::new();
    let checks = [
        ("crates/larp-gpu", "gpu"),
        ("crates/larp-shader", "shader"),
        ("crates/larp-pipeline", "pipeline"),
        ("crates/larp-game", "game"),
        ("shaders/replace", "shader-replace"),
        ("shaders/disabled", "shader-disabled"),
        ("apps/larp", "app"),
    ];
    for (rel, name) in checks {
        if root.join(rel).exists() {
            areas.push(name.to_string());
        }
    }
    areas
}

/// Compara dos inventarios por ruta relativa y huella SHA-256.
pub fn compare(a: &GraphicInventory, b: &GraphicInventory) -> InventoryDiff {
    let map_a: BTreeMap<&str, &ShaderEntry> =
        a.shaders.iter().map(|s| (s.path.as_str(), s)).collect();
    let map_b: BTreeMap<&str, &ShaderEntry> =
        b.shaders.iter().map(|s| (s.path.as_str(), s)).collect();

    let mut only_a = Vec::new();
    let mut only_b = Vec::new();
    let mut modified = Vec::new();
    let mut identical = 0usize;

    for (path, sa) in &map_a {
        match map_b.get(path) {
            None => only_a.push(path.to_string()),
            Some(sb) if sb.sha256 == sa.sha256 => identical += 1,
            Some(sb) => modified.push(ModifiedShader {
                path: path.to_string(),
                sha256_a: sa.sha256.clone(),
                sha256_b: sb.sha256.clone(),
                bytes_a: sa.bytes,
                bytes_b: sb.bytes,
            }),
        }
    }
    for path in map_b.keys() {
        if !map_a.contains_key(path) {
            only_b.push(path.to_string());
        }
    }

    let bin_a: BTreeMap<&str, &BinaryEntry> =
        a.binaries.iter().map(|s| (s.path.as_str(), s)).collect();
    let bin_b: BTreeMap<&str, &BinaryEntry> =
        b.binaries.iter().map(|s| (s.path.as_str(), s)).collect();
    let mut bin_only_a = Vec::new();
    let mut bin_only_b = Vec::new();
    let mut bin_modified = Vec::new();
    for (path, sa) in &bin_a {
        match bin_b.get(path) {
            None => bin_only_a.push(path.to_string()),
            Some(sb) if sb.sha256 == sa.sha256 => {}
            Some(sb) => bin_modified.push(ModifiedShader {
                path: path.to_string(),
                sha256_a: sa.sha256.clone(),
                sha256_b: sb.sha256.clone(),
                bytes_a: sa.bytes,
                bytes_b: sb.bytes,
            }),
        }
    }
    for path in bin_b.keys() {
        if !bin_a.contains_key(path) {
            bin_only_b.push(path.to_string());
        }
    }

    let union: std::collections::BTreeSet<&str> =
        map_a.keys().chain(map_b.keys()).copied().collect();
    let total = union.len().max(1) as f64;
    let differing = only_a.len() + only_b.len() + modified.len();
    let divergence = (differing as f64 / total).min(1.0);

    let verdict = if differing == 0 && bin_modified.is_empty() {
        "identicos: mismo conjunto de shaders y mismas huellas".to_string()
    } else if divergence >= 0.5 {
        format!(
            "divergentes: {differing} de {total:.0} shaders difieren ({:.0} %)",
            divergence * 100.0
        )
    } else {
        format!(
            "proximos: {differing} de {total:.0} shaders difieren ({:.0} %)",
            divergence * 100.0
        )
    };

    InventoryDiff {
        a: a.project.clone(),
        b: b.project.clone(),
        mode_a: a.mode.clone(),
        mode_b: b.mode.clone(),
        shaders_only_a: only_a,
        shaders_only_b: only_b,
        shaders_modified: modified,
        shaders_identical: identical,
        binaries_only_a: bin_only_a,
        binaries_only_b: bin_only_b,
        binaries_modified: bin_modified,
        divergence,
        verdict,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv(project: &str, shaders: &[(&str, &str)]) -> GraphicInventory {
        GraphicInventory {
            project: project.to_string(),
            root: String::new(),
            mode: "source".to_string(),
            shaders: shaders
                .iter()
                .map(|(p, h)| ShaderEntry {
                    path: (*p).to_string(),
                    sha256: (*h).to_string(),
                    bytes: 1,
                })
                .collect(),
            binaries: Vec::new(),
            settings: Vec::new(),
            summary: Summary::default(),
        }
    }

    #[test]
    fn divergencia_usa_la_union_y_nunca_pasa_de_uno() {
        let a = inv("a", &[("x.hlsl", "1"), ("y.hlsl", "2")]);
        let b = inv("b", &[("x.hlsl", "9"), ("z.hlsl", "3")]);
        let d = compare(&a, &b);
        assert_eq!(d.shaders_identical, 0);
        assert_eq!(d.shaders_only_a, vec!["y.hlsl"]);
        assert_eq!(d.shaders_only_b, vec!["z.hlsl"]);
        assert_eq!(d.shaders_modified.len(), 1);
        assert!(d.divergence <= 1.0, "divergence={}", d.divergence);
        assert!((d.divergence - 1.0).abs() < 1e-9);
    }

    #[test]
    fn inventarios_identicos_dan_divergencia_cero() {
        let a = inv("a", &[("x.hlsl", "1")]);
        let b = inv("b", &[("x.hlsl", "1")]);
        let d = compare(&a, &b);
        assert_eq!(d.shaders_identical, 1);
        assert_eq!(d.divergence, 0.0);
        assert!(d.verdict.starts_with("identicos"));
    }

    #[test]
    fn divergencia_parcial_se_reporta_como_proximos() {
        let a = inv("a", &[("x.hlsl", "1"), ("y.hlsl", "2"), ("z.hlsl", "3")]);
        let b = inv("b", &[("x.hlsl", "1"), ("y.hlsl", "2"), ("z.hlsl", "9")]);
        let d = compare(&a, &b);
        assert!((d.divergence - 1.0 / 3.0).abs() < 1e-9, "{}", d.divergence);
        assert!(d.verdict.starts_with("proximos"));
    }
}
