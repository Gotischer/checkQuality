//! Compuerta de equidad: decide si dos proyectos se pueden comparar.
//!
//! Comparar con ajustes distintos mide otra cosa. Un upscaler distinto mide
//! upscalers; una resolucion distinta mide escalado. Esta compuerta lee los
//! ajustes de cada proyecto y rechaza la comparacion cuando difieren las claves
//! que cambian la imagen.

use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Claves que no cambian la imagen: solo ritmo, latencia o idioma.
const NON_IMAGE_KEYS: &[&str] = &[
    "frame_rate",
    "reflex",
    "sync_interval",
    "language",
    "first_person",
    "desired_fps",
    "vsync",
    "max_fps",
];

/// Valor que significa "lo que decida el juego".
pub const DEFAULT_VALUE: &str = "default";

/// Ajustes de un proyecto, ya normalizados.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings {
    pub values: BTreeMap<String, String>,
}

impl Settings {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(|s| s.as_str())
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

fn normalize_key(key: &str) -> String {
    key.trim().to_ascii_lowercase().replace('-', "_")
}

fn normalize_value(value: &str) -> String {
    value.trim().trim_matches('"').to_ascii_lowercase()
}

/// Lee un INI y devuelve las claves de todas sus secciones.
///
/// Las claves se guardan sin la seccion: `[picture] upscaler = dlss` queda como
/// `upscaler = dlss`. Si una clave se repite, gana la ultima.
pub fn parse_ini(text: &str) -> Settings {
    let mut values = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with(';')
            || line.starts_with('#')
            || line.starts_with('[')
        {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = normalize_key(key);
            if key.is_empty() {
                continue;
            }
            values.insert(key, normalize_value(value));
        }
    }
    Settings { values }
}

/// Lee los ajustes de kelvaroq: `{"settings": {...}}` o un objeto plano.
pub fn parse_kelvaroq_json(text: &str) -> Result<Settings, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|e| format!("ajustes que no son JSON: {e}"))?;
    let object = value
        .get("settings")
        .and_then(|v| v.as_object())
        .or_else(|| value.as_object())
        .ok_or_else(|| "los ajustes no son un objeto".to_string())?;
    let mut values = BTreeMap::new();
    for (key, raw) in object {
        let text = match raw {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            _ => continue,
        };
        values.insert(normalize_key(key), normalize_value(&text));
    }
    Ok(Settings { values })
}

/// Carga ajustes desde `.json` (kelvaroq) o cualquier otro archivo como INI.
pub fn load(path: &Path) -> Result<Settings, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?;
    let is_json = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("json"))
        .unwrap_or(false);
    if is_json {
        parse_kelvaroq_json(&text)
    } else {
        Ok(parse_ini(&text))
    }
}

/// Una clave que difiere entre los dos proyectos.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Difference {
    pub key: String,
    pub a: Option<String>,
    pub b: Option<String>,
    /// Cierto cuando un lado dice `default` y el otro un valor concreto: el
    /// ajuste efectivo es desconocido y hay que comprobarlo en el juego.
    pub indeterminate: bool,
}

/// Resultado de la compuerta.
#[derive(Debug, Clone, Serialize)]
pub struct FairnessReport {
    pub a: String,
    pub b: String,
    pub comparable: bool,
    /// Claves presentes en los dos lados con valores distintos: bloquean.
    pub differences: Vec<Difference>,
    /// Claves de imagen que solo un lado expone: el valor efectivo se desconoce.
    pub unverifiable: Vec<Difference>,
    /// Claves no visuales que difieren: no bloquean.
    pub ignored: Vec<String>,
    pub shared_keys: usize,
    pub verdict: String,
}

fn is_image_key(key: &str) -> bool {
    !NON_IMAGE_KEYS.contains(&key)
}

/// Claves que mas pesan en la imagen: se listan primero.
const CRITICAL_KEYS: &[&str] = &[
    "resolution",
    "render_scale",
    "upscaler",
    "upscaler_mode",
    "upscaler_sharpening",
    "sharpen_intensity",
    "frame_generation",
    "frame_generator",
    "ray_reconstruction",
    "taa",
    "motion_blur",
    "scaling_mode",
];

fn critical_rank(key: &str) -> usize {
    CRITICAL_KEYS
        .iter()
        .position(|k| *k == key)
        .unwrap_or(CRITICAL_KEYS.len())
}

/// Compara los ajustes de dos proyectos.
pub fn check(a: &Settings, b: &Settings, name_a: &str, name_b: &str) -> FairnessReport {
    let keys: BTreeSet<&String> = a.values.keys().chain(b.values.keys()).collect();
    let mut differences = Vec::new();
    let mut unverifiable = Vec::new();
    let mut ignored = Vec::new();
    let mut shared = 0usize;

    for key in keys {
        let va = a.values.get(key);
        let vb = b.values.get(key);
        let both = va.is_some() && vb.is_some();
        if both {
            shared += 1;
        }
        if !is_image_key(key) {
            if va != vb {
                ignored.push(key.clone());
            }
            continue;
        }
        if va == vb {
            continue;
        }
        let entry = Difference {
            key: key.clone(),
            a: va.cloned(),
            b: vb.cloned(),
            indeterminate: !both
                || matches!(va.map(|s| s.as_str()), Some(DEFAULT_VALUE))
                || matches!(vb.map(|s| s.as_str()), Some(DEFAULT_VALUE)),
        };
        if both {
            differences.push(entry);
        } else {
            unverifiable.push(entry);
        }
    }

    let comparable = differences.is_empty() && unverifiable.is_empty();
    differences.sort_by(|x, y| {
        critical_rank(&x.key)
            .cmp(&critical_rank(&y.key))
            .then_with(|| x.key.cmp(&y.key))
    });
    unverifiable.sort_by(|x, y| {
        critical_rank(&x.key)
            .cmp(&critical_rank(&y.key))
            .then_with(|| x.key.cmp(&y.key))
    });
    let verdict = if comparable {
        format!("{name_a} y {name_b} son comparables: ningun ajuste de imagen difiere")
    } else {
        let firm = differences.iter().filter(|d| !d.indeterminate).count();
        let soft = differences.len() - firm;
        let mut parts = Vec::new();
        if !differences.is_empty() {
            parts.push(format!(
                "{} ajustes de imagen difieren ({firm} firmes, {soft} indeterminados)",
                differences.len()
            ));
        }
        if !unverifiable.is_empty() {
            parts.push(format!(
                "{} claves de imagen solo las expone un lado",
                unverifiable.len()
            ));
        }
        format!(
            "{name_a} y {name_b} NO son comparables: {}",
            parts.join(" y ")
        )
    };

    FairnessReport {
        a: name_a.to_string(),
        b: name_b.to_string(),
        comparable,
        differences,
        unverifiable,
        ignored,
        shared_keys: shared,
        verdict,
    }
}

/// Accion propuesta para igualar un ajuste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanAction {
    /// El candidato expone la clave y el valor de referencia es concreto.
    Set,
    /// Falta un valor concreto en alguno de los dos lados: hay que comprobarlo.
    Verify,
    /// El candidato no expone esa clave.
    NotExposed,
}

/// Una linea del plan de igualacion.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PlanEntry {
    pub key: String,
    pub reference: Option<String>,
    pub candidate: Option<String>,
    pub action: PlanAction,
}

/// Plan para llevar un candidato a los ajustes de la referencia.
#[derive(Debug, Clone, Serialize)]
pub struct EqualizePlan {
    pub reference: String,
    pub candidate: String,
    pub entries: Vec<PlanEntry>,
    pub settable: usize,
    pub to_verify: usize,
    pub not_exposed: usize,
    pub verdict: String,
}

/// Calcula que hay que cambiar en `candidate` para igualar `reference`.
pub fn equalize(
    reference: &Settings,
    candidate: &Settings,
    name_ref: &str,
    name_cand: &str,
) -> EqualizePlan {
    let keys: BTreeSet<&String> = reference
        .values
        .keys()
        .chain(candidate.values.keys())
        .collect();
    let mut entries = Vec::new();

    for key in keys {
        if !is_image_key(key) {
            continue;
        }
        let vr = reference.values.get(key);
        let vc = candidate.values.get(key);
        if vr == vc {
            continue;
        }
        let action = match (vr, vc) {
            (Some(r), Some(_)) if r.as_str() != DEFAULT_VALUE => PlanAction::Set,
            (Some(_), Some(_)) => PlanAction::Verify,
            (Some(_), None) => PlanAction::NotExposed,
            (None, Some(_)) => PlanAction::Verify,
            (None, None) => continue,
        };
        entries.push(PlanEntry {
            key: key.clone(),
            reference: vr.cloned(),
            candidate: vc.cloned(),
            action,
        });
    }

    entries.sort_by(|x, y| {
        critical_rank(&x.key)
            .cmp(&critical_rank(&y.key))
            .then_with(|| x.key.cmp(&y.key))
    });

    let settable = entries
        .iter()
        .filter(|e| e.action == PlanAction::Set)
        .count();
    let to_verify = entries
        .iter()
        .filter(|e| e.action == PlanAction::Verify)
        .count();
    let not_exposed = entries
        .iter()
        .filter(|e| e.action == PlanAction::NotExposed)
        .count();

    let verdict = if entries.is_empty() {
        format!("{name_cand} ya coincide con {name_ref} en todos los ajustes de imagen")
    } else {
        format!(
            "{name_cand} frente a {name_ref}: {settable} ajustes que igualar, {to_verify} que comprobar, {not_exposed} que {name_cand} no expone"
        )
    };

    EqualizePlan {
        reference: name_ref.to_string(),
        candidate: name_cand.to_string(),
        entries,
        settable,
        to_verify,
        not_exposed,
        verdict,
    }
}

/// Interpreta una seleccion del usuario: `all`, `none`, `1,3,5` o `1-4`.
///
/// Los indices son 1-based, como se muestran en pantalla.
pub fn parse_selection(input: &str, len: usize) -> Result<Vec<usize>, String> {
    let text = input.trim().to_ascii_lowercase();
    if text.is_empty() || text == "none" || text == "n" {
        return Ok(Vec::new());
    }
    if text == "all" || text == "a" || text == "*" {
        return Ok((0..len).collect());
    }
    let mut out = Vec::new();
    for part in text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((from, to)) = part.split_once('-') {
            let from: usize = from
                .trim()
                .parse()
                .map_err(|_| format!("rango invalido: {part}"))?;
            let to: usize = to
                .trim()
                .parse()
                .map_err(|_| format!("rango invalido: {part}"))?;
            if from == 0 || to == 0 || from > to || to > len {
                return Err(format!("rango fuera de 1..={len}: {part}"));
            }
            out.extend((from - 1)..to);
        } else {
            let index: usize = part
                .parse()
                .map_err(|_| format!("indice invalido: {part}"))?;
            if index == 0 || index > len {
                return Err(format!("indice fuera de 1..={len}: {index}"));
            }
            out.push(index - 1);
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// Un cambio escrito en el archivo de ajustes.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AppliedChange {
    pub key: String,
    pub from: Option<String>,
    pub to: String,
}

/// Resultado de escribir un plan en un archivo de ajustes.
#[derive(Debug, Clone, Serialize)]
pub struct ApplyReport {
    pub path: String,
    pub backup: Option<String>,
    pub applied: Vec<AppliedChange>,
    pub skipped: Vec<String>,
    pub verdict: String,
}

/// Aplica cambios a un INI conservando comentarios, orden, secciones y espaciado.
///
/// Solo sustituye el valor de las claves presentes; las que no existen se
/// devuelven en `skipped` en lugar de inventarse una linea.
pub fn apply_to_ini(
    text: &str,
    changes: &[(String, String)],
) -> (String, Vec<AppliedChange>, Vec<String>) {
    let mut pending: BTreeMap<String, String> = changes
        .iter()
        .map(|(k, v)| (normalize_key(k), normalize_value(v)))
        .collect();
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut applied = Vec::new();
    let mut out = String::with_capacity(text.len() + 64);

    for line in text.lines() {
        let trimmed = line.trim();
        let structural = trimmed.starts_with(';')
            || trimmed.starts_with('#')
            || trimmed.starts_with('[')
            || trimmed.is_empty();
        if !structural {
            if let Some(idx) = line.find('=') {
                let left = &line[..idx];
                let key = normalize_key(left);
                if let Some(value) = pending.remove(&key) {
                    let rest = &line[idx + 1..];
                    let ws: String = rest
                        .chars()
                        .take_while(|c| *c == ' ' || *c == '\t')
                        .collect();
                    let from = rest.trim();
                    applied.push(AppliedChange {
                        key: key.clone(),
                        from: if from.is_empty() {
                            None
                        } else {
                            Some(normalize_value(from))
                        },
                        to: value.clone(),
                    });
                    out.push_str(left);
                    out.push('=');
                    out.push_str(&ws);
                    out.push_str(&value);
                    out.push_str(newline);
                    continue;
                }
            }
        }
        out.push_str(line);
        out.push_str(newline);
    }

    if !text.ends_with('\n') && out.ends_with(newline) {
        out.truncate(out.len() - newline.len());
    }

    let skipped: Vec<String> = pending.keys().cloned().collect();
    (out, applied, skipped)
}

/// Marca de tiempo para el nombre de la copia de seguridad.
pub fn backup_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

/// Escribe los cambios en `path`, dejando una copia `<path>.bak-<marca>`.
pub fn apply_file(path: &Path, changes: &[(String, String)]) -> Result<ApplyReport, String> {
    let original = std::fs::read_to_string(path)
        .map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?;
    let (updated, applied, skipped) = apply_to_ini(&original, changes);
    if applied.is_empty() {
        return Ok(ApplyReport {
            path: path.display().to_string(),
            backup: None,
            applied,
            skipped,
            verdict: "no se aplico ningun cambio: ninguna clave existe en el archivo".to_string(),
        });
    }
    let backup = path.with_extension(format!(
        "{}bak-{}",
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| format!("{e}."))
            .unwrap_or_default(),
        backup_stamp()
    ));
    std::fs::write(&backup, &original)
        .map_err(|e| format!("no se pudo escribir la copia {}: {e}", backup.display()))?;
    std::fs::write(path, &updated)
        .map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))?;
    let verdict = format!(
        "{} ajustes aplicados en {} (copia en {})",
        applied.len(),
        path.display(),
        backup.display()
    );
    Ok(ApplyReport {
        path: path.display().to_string(),
        backup: Some(backup.display().to_string()),
        applied,
        skipped,
        verdict,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LARP: &str = "[picture]\nresolution = 2560x1440\nupscaler = dlss\nupscaler_mode = quality\nframe_generation = 2x\nreflex = boost\nframe_rate = default\n";

    const VODKA: &str = "[picture]\nupscaler = dlss\nupscaler_mode = quality\nframe_generation = 2x\nreflex = on\nframe_rate = 60\n";

    #[test]
    fn ini_ignora_secciones_comentarios_y_vacios() {
        let s = parse_ini("; comentario\n[picture]\n\nupscaler = DLSS\n# otro\n");
        assert_eq!(s.get("upscaler"), Some("dlss"));
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn ini_normaliza_guiones_y_mayusculas() {
        let s = parse_ini("[x]\nFrame-Rate = 60\n");
        assert_eq!(s.get("frame_rate"), Some("60"));
    }

    #[test]
    fn json_de_kelvaroq_usa_la_clave_settings() {
        let s = parse_kelvaroq_json(r#"{"settings":{"upscaler":"dlss","render_scale":"77%"}}"#)
            .unwrap();
        assert_eq!(s.get("upscaler"), Some("dlss"));
        assert_eq!(s.get("render_scale"), Some("77%"));
    }

    #[test]
    fn json_plano_tambien_vale() {
        let s = parse_kelvaroq_json(r#"{"taa":"on"}"#).unwrap();
        assert_eq!(s.get("taa"), Some("on"));
    }

    #[test]
    fn json_invalido_es_error() {
        assert!(parse_kelvaroq_json("no json").is_err());
        assert!(parse_kelvaroq_json("[1,2]").is_err());
    }

    #[test]
    fn frame_rate_y_reflex_no_bloquean_la_comparacion() {
        let a = parse_ini("[picture]\nupscaler = dlss\nframe_rate = default\nreflex = boost\n");
        let b = parse_ini("[picture]\nupscaler = dlss\nframe_rate = 60\nreflex = on\n");
        let r = check(&a, &b, "larp", "vodka");
        assert!(r.comparable, "diferencias: {:?}", r.differences);
        assert!(r.ignored.contains(&"frame_rate".to_string()));
        assert!(r.ignored.contains(&"reflex".to_string()));
    }

    #[test]
    fn larp_y_vodka_reales_no_son_comparables_por_resolucion() {
        let a = parse_ini(LARP);
        let b = parse_ini(VODKA);
        let r = check(&a, &b, "larp", "vodka");
        assert!(!r.comparable);
        assert!(r.differences.is_empty(), "{:?}", r.differences);
        let keys: Vec<&str> = r.unverifiable.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(keys, vec!["resolution"], "{keys:?}");
        assert!(r.ignored.contains(&"frame_rate".to_string()));
        assert!(r.ignored.contains(&"reflex".to_string()));
    }

    #[test]
    fn upscaler_distinto_bloquea_la_comparacion() {
        let a = parse_ini("[picture]\nupscaler = dlss\n");
        let b = parse_ini("[picture]\nupscaler = fsr\n");
        let r = check(&a, &b, "a", "b");
        assert!(!r.comparable);
        assert_eq!(r.differences.len(), 1);
        assert_eq!(r.differences[0].key, "upscaler");
        assert!(!r.differences[0].indeterminate);
        assert!(r.verdict.contains("NO son comparables"));
    }

    #[test]
    fn resolucion_ausente_contra_presente_es_no_verificable() {
        let a = parse_ini("[picture]\nresolution = 2560x1440\n");
        let b = parse_ini("[picture]\nupscaler = dlss\n");
        let r = check(&a, &b, "larp", "vodka");
        assert!(!r.comparable);
        assert!(r.differences.is_empty());
        assert_eq!(r.unverifiable[0].key, "resolution");
        assert_eq!(r.unverifiable[0].a.as_deref(), Some("2560x1440"));
        assert_eq!(r.unverifiable[0].b, None);
        assert!(r.unverifiable[0].indeterminate);
    }

    #[test]
    fn default_contra_concreto_es_indeterminado() {
        let a = parse_ini("[picture]\nupscaler_mode = default\n");
        let b = parse_ini("[picture]\nupscaler_mode = quality\n");
        let r = check(&a, &b, "a", "b");
        assert!(!r.comparable);
        assert!(r.differences[0].indeterminate);
        assert!(r.verdict.contains("1 indeterminados"));
    }

    #[test]
    fn las_claves_criticas_se_listan_primero() {
        let a = parse_ini("[picture]\nresolution = 2560x1440\nzzz_key = 1\n");
        let b = parse_ini("[picture]\nupscaler = dlss\n");
        let r = check(&a, &b, "a", "b");
        let keys: Vec<&str> = r.unverifiable.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(keys, vec!["resolution", "upscaler", "zzz_key"], "{keys:?}");
    }

    #[test]
    fn ajustes_identicos_son_comparables() {
        let a = parse_ini(LARP);
        let b = parse_ini(LARP);
        let r = check(&a, &b, "larp", "larp");
        assert!(r.comparable);
        assert!(r.differences.is_empty());
        assert!(r.verdict.contains("comparables"));
    }

    #[test]
    fn kelvaroq_custom_contra_quality_no_es_comparable() {
        let larp = parse_ini("[picture]\nupscaler = dlss\nupscaler_mode = quality\n");
        let kel = parse_kelvaroq_json(
            r#"{"settings":{"upscaler":"dlss","upscaler_mode":"custom","render_scale":"77%"}}"#,
        )
        .unwrap();
        let r = check(&larp, &kel, "larp", "kelvaroq");
        assert!(!r.comparable);
        let firm: Vec<&str> = r.differences.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(firm, vec!["upscaler_mode"], "{firm:?}");
        let only: Vec<&str> = r.unverifiable.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(only, vec!["render_scale"], "{only:?}");
    }

    #[test]
    fn plan_marca_igualar_comprobar_y_no_expuesto() {
        let reference = parse_kelvaroq_json(
            r#"{"settings":{"upscaler":"dlss","upscaler_mode":"custom","rt_lod_light_shadows":"on","bvh_quality":"ultra"}}"#,
        )
        .unwrap();
        let candidate = parse_ini(
            "[picture]\nupscaler = dlss\nupscaler_mode = quality\nrt_lod_light_shadows = off\n",
        );
        let plan = equalize(&reference, &candidate, "kelvaroq", "larp");
        assert_eq!(plan.settable, 2, "{:?}", plan.entries);
        assert_eq!(plan.not_exposed, 1);
        assert_eq!(plan.to_verify, 0);
        let by_key = |k: &str| plan.entries.iter().find(|e| e.key == k).unwrap();
        assert_eq!(by_key("upscaler_mode").action, PlanAction::Set);
        assert_eq!(by_key("upscaler_mode").reference.as_deref(), Some("custom"));
        assert_eq!(
            by_key("upscaler_mode").candidate.as_deref(),
            Some("quality")
        );
        assert_eq!(by_key("rt_lod_light_shadows").action, PlanAction::Set);
        assert_eq!(by_key("bvh_quality").action, PlanAction::NotExposed);
        assert!(
            plan.verdict.contains("2 ajustes que igualar"),
            "{}",
            plan.verdict
        );
    }

    #[test]
    fn plan_marca_comprobar_cuando_la_referencia_dice_default() {
        let reference = parse_ini("[picture]\nupscaler_mode = default\n");
        let candidate = parse_ini("[picture]\nupscaler_mode = quality\n");
        let plan = equalize(&reference, &candidate, "kelvaroq", "larp");
        assert_eq!(plan.to_verify, 1);
        assert_eq!(plan.settable, 0);
        assert_eq!(plan.entries[0].action, PlanAction::Verify);
    }

    #[test]
    fn plan_vacio_cuando_ya_coinciden() {
        let a = parse_ini("[picture]\nupscaler = dlss\n");
        let plan = equalize(&a, &a, "kelvaroq", "larp");
        assert!(plan.entries.is_empty());
        assert!(plan.verdict.contains("ya coincide"), "{}", plan.verdict);
    }

    #[test]
    fn plan_ignora_claves_no_visuales() {
        let reference = parse_ini("[picture]\nframe_rate = 60\nreflex = on\n");
        let candidate = parse_ini("[picture]\nframe_rate = 30\nreflex = off\n");
        let plan = equalize(&reference, &candidate, "kelvaroq", "larp");
        assert!(plan.entries.is_empty(), "{:?}", plan.entries);
    }

    #[test]
    fn seleccion_acepta_all_none_lista_y_rango() {
        assert_eq!(parse_selection("all", 4).unwrap(), vec![0, 1, 2, 3]);
        assert_eq!(parse_selection("", 4).unwrap(), Vec::<usize>::new());
        assert_eq!(parse_selection("none", 4).unwrap(), Vec::<usize>::new());
        assert_eq!(parse_selection("1,3", 4).unwrap(), vec![0, 2]);
        assert_eq!(parse_selection("2-4", 4).unwrap(), vec![1, 2, 3]);
        assert_eq!(parse_selection("1,1,2", 4).unwrap(), vec![0, 1]);
    }

    #[test]
    fn seleccion_rechaza_fuera_de_rango_y_basura() {
        assert!(parse_selection("0", 4).is_err());
        assert!(parse_selection("5", 4).is_err());
        assert!(parse_selection("3-1", 4).is_err());
        assert!(parse_selection("1-9", 4).is_err());
        assert!(parse_selection("abc", 4).is_err());
    }

    #[test]
    fn aplicar_conserva_comentarios_orden_y_espaciado() {
        let text =
            "; cabecera\n[picture]\nupscaler = dlss\nupscaler_mode = quality\nframe_rate = 60\n";
        let changes = vec![("upscaler_mode".to_string(), "custom".to_string())];
        let (out, applied, skipped) = apply_to_ini(text, &changes);
        assert_eq!(
            out,
            "; cabecera\n[picture]\nupscaler = dlss\nupscaler_mode = custom\nframe_rate = 60\n"
        );
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].key, "upscaler_mode");
        assert_eq!(applied[0].from.as_deref(), Some("quality"));
        assert_eq!(applied[0].to, "custom");
        assert!(skipped.is_empty());
    }

    #[test]
    fn aplicar_no_inventa_claves_ausentes() {
        let text = "[picture]\nupscaler = dlss\n";
        let changes = vec![("render_scale".to_string(), "77%".to_string())];
        let (out, applied, skipped) = apply_to_ini(text, &changes);
        assert_eq!(out, text);
        assert!(applied.is_empty());
        assert_eq!(skipped, vec!["render_scale".to_string()]);
    }

    #[test]
    fn aplicar_conserva_crlf() {
        let text = "[picture]\r\nupscaler = dlss\r\n";
        let changes = vec![("upscaler".to_string(), "fsr".to_string())];
        let (out, _, _) = apply_to_ini(text, &changes);
        assert_eq!(out, "[picture]\r\nupscaler = fsr\r\n");
    }

    #[test]
    fn aplicar_no_toca_claves_comentadas() {
        let text = "[picture]\n; upscaler = dlss\nupscaler = fsr\n";
        let changes = vec![("upscaler".to_string(), "xess".to_string())];
        let (out, applied, _) = apply_to_ini(text, &changes);
        assert_eq!(out, "[picture]\n; upscaler = dlss\nupscaler = xess\n");
        assert_eq!(applied.len(), 1);
    }

    #[test]
    fn aplicar_archivo_deja_copia_y_cambia_valor() {
        let dir = std::env::temp_dir().join("gfxcompare_apply_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.ini");
        std::fs::write(&path, "[picture]\nupscaler_mode = quality\n").unwrap();

        let report = apply_file(
            &path,
            &[("upscaler_mode".to_string(), "custom".to_string())],
        )
        .unwrap();
        assert_eq!(report.applied.len(), 1);
        let backup = report.backup.expect("debe haber copia");
        assert!(std::path::Path::new(&backup).exists());
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(after.contains("upscaler_mode = custom"), "{after}");
        let before = std::fs::read_to_string(&backup).unwrap();
        assert!(before.contains("upscaler_mode = quality"), "{before}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn aplicar_archivo_sin_claves_no_escribe_nada() {
        let dir = std::env::temp_dir().join("gfxcompare_apply_none");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.ini");
        std::fs::write(&path, "[picture]\nupscaler = dlss\n").unwrap();
        let report = apply_file(&path, &[("inexistente".to_string(), "1".to_string())]).unwrap();
        assert!(report.applied.is_empty());
        assert!(report.backup.is_none());
        assert!(report.verdict.contains("no se aplico"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
