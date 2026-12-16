//! Ayudas de interfaz: deteccion de arrastrar y soltar y opciones del menu.

use std::path::Path;

/// Extensiones que la herramienta sabe leer como captura.
const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "bmp", "tga", "webp"];

/// Cierto si la ruta parece una captura por su extension.
pub fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| IMAGE_EXT.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Cierto si todas las rutas existen y son capturas.
pub fn all_images(paths: &[std::path::PathBuf]) -> bool {
    !paths.is_empty() && paths.iter().all(|p| p.is_file() && is_image_path(p))
}

/// Opcion del menu interactivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuChoice {
    Score,
    Compare,
    Fairness,
    Plan,
    KelvaroqShots,
    Scan,
    Shaders,
    Frames,
    Quit,
}

impl MenuChoice {
    /// Interpreta lo que escribio el usuario. Vacio equivale a salir.
    pub fn parse(input: &str) -> Option<Self> {
        match input.trim() {
            "1" => Some(Self::Score),
            "2" => Some(Self::Compare),
            "3" => Some(Self::Fairness),
            "4" => Some(Self::Plan),
            "5" => Some(Self::KelvaroqShots),
            "6" => Some(Self::Scan),
            "7" => Some(Self::Shaders),
            "8" => Some(Self::Frames),
            "" | "0" | "q" | "Q" | "s" | "salir" => Some(Self::Quit),
            _ => None,
        }
    }

    /// Texto que se muestra en el menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Score => "Puntuar capturas y rankear proyectos",
            Self::Compare => "Comparar dos capturas del mismo encuadre",
            Self::Fairness => "Comprobar si dos proyectos son comparables",
            Self::Plan => "Plan para igualar ajustes a kelvaroq",
            Self::KelvaroqShots => "Descargar capturas de kelvaroq",
            Self::Scan => "Inventario grafico de un proyecto",
            Self::Shaders => "Comparar shaders de dos proyectos",
            Self::Frames => "Filtrar pantallas de carga en una carpeta de capturas",
            Self::Quit => "Salir",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn reconoce_extensiones_de_captura() {
        assert!(is_image_path(Path::new("a.png")));
        assert!(is_image_path(Path::new("a.PNG")));
        assert!(is_image_path(Path::new("a.jpeg")));
        assert!(!is_image_path(Path::new("a.txt")));
        assert!(!is_image_path(Path::new("a")));
    }

    #[test]
    fn todas_las_rutas_deben_ser_capturas_existentes() {
        let dir = std::env::temp_dir().join("gfxcompare_ux_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("a.png");
        std::fs::write(&png, b"x").unwrap();
        assert!(all_images(std::slice::from_ref(&png)));
        assert!(!all_images(&[]));
        assert!(!all_images(&[png, dir.join("no_existe.png")]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn menu_interpreta_numeros_y_salir() {
        assert_eq!(MenuChoice::parse("1"), Some(MenuChoice::Score));
        assert_eq!(MenuChoice::parse(" 2 "), Some(MenuChoice::Compare));
        assert_eq!(MenuChoice::parse("7"), Some(MenuChoice::Shaders));
        assert_eq!(MenuChoice::parse("8"), Some(MenuChoice::Frames));
        assert_eq!(MenuChoice::parse("0"), Some(MenuChoice::Quit));
        assert_eq!(MenuChoice::parse(""), Some(MenuChoice::Quit));
        assert_eq!(MenuChoice::parse("salir"), Some(MenuChoice::Quit));
        assert_eq!(MenuChoice::parse("99"), None);
        assert_eq!(MenuChoice::parse("hola"), None);
    }

    #[test]
    fn cada_opcion_tiene_etiqueta() {
        for choice in [
            MenuChoice::Score,
            MenuChoice::Compare,
            MenuChoice::Fairness,
            MenuChoice::Plan,
            MenuChoice::KelvaroqShots,
            MenuChoice::Scan,
            MenuChoice::Shaders,
            MenuChoice::Frames,
            MenuChoice::Quit,
        ] {
            assert!(!choice.label().is_empty());
        }
    }

    #[test]
    fn all_images_acepta_varias() {
        let dir = std::env::temp_dir().join("gfxcompare_ux_multi");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a: PathBuf = dir.join("a.png");
        let b: PathBuf = dir.join("b.png");
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"y").unwrap();
        assert!(all_images(&[a, b]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
