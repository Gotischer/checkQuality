//! Definicion de la interfaz de linea de comandos.

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "gfxcompare",
    version,
    about = "Compara la calidad grafica de capas de compatibilidad (larp, vodka, kelvaroq)"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Inventario grafico de un proyecto: shaders, binarios y ajustes.
    Scan {
        /// Raiz del proyecto.
        root: PathBuf,
        /// Nombre con el que se etiqueta el proyecto.
        #[arg(long)]
        project: Option<String>,
        /// Escribe el inventario JSON en esta ruta.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Compara el inventario de shaders de dos proyectos.
    Shaders {
        /// Proyecto A (con fuente o binarios).
        a: PathBuf,
        /// Proyecto B (con fuente o binarios).
        b: PathBuf,
        #[arg(long)]
        name_a: Option<String>,
        #[arg(long)]
        name_b: Option<String>,
        /// Escribe el informe JSON en esta ruta.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Compara dos capturas y emite metricas y artefactos visuales.
    Compare {
        /// Captura del proyecto A.
        a: PathBuf,
        /// Captura del proyecto B.
        b: PathBuf,
        /// Umbral de diferencia por canal para contar un pixel como cambiado.
        #[arg(long, default_value_t = 2)]
        threshold: u8,
        /// Factor de amplificacion del mapa de diferencia.
        #[arg(long, default_value_t = 8)]
        gain: u32,
        /// Directorio donde escribir metricas, PNG e informes.
        #[arg(long)]
        out_dir: Option<PathBuf>,
        /// Imprime las metricas como JSON en stdout.
        #[arg(long)]
        json: bool,
        /// Normaliza ambas capturas al menor tamano comun antes de medir.
        #[arg(long)]
        normalize: bool,
        /// Guarda ademas la tarjeta resumen como PNG en esta ruta.
        #[arg(long)]
        image: Option<PathBuf>,
    },
    /// Integracion opcional con kelvaroq por su servidor MCP.
    Kelvaroq {
        #[command(subcommand)]
        action: KelvaroqAction,
    },
    /// Comprueba si dos proyectos se pueden comparar con justicia.
    Fairness {
        /// Ajustes de A: `.ini` de larp/vodka o `.json` de kelvaroq.
        a: PathBuf,
        /// Ajustes de B.
        b: PathBuf,
        #[arg(long)]
        name_a: Option<String>,
        #[arg(long)]
        name_b: Option<String>,
        /// Escribe el informe JSON en esta ruta.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Trata A como referencia y emite el plan para igualar B.
        #[arg(long)]
        plan: bool,
        /// Pregunta que ajustes del plan aplicar.
        #[arg(long)]
        interactive: bool,
        /// Escribe los ajustes seleccionados en el archivo de B, con copia previa.
        #[arg(long)]
        apply: bool,
    },
    /// Puntua la calidad de una o varias capturas sin necesidad de referencia.
    Score {
        /// Capturas a puntuar.
        images: Vec<PathBuf>,
        /// Etiqueta de proyecto por captura, en el mismo orden.
        #[arg(long = "label")]
        labels: Vec<String>,
        /// Escribe el informe JSON en esta ruta.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Escribe el informe HTML en esta ruta.
        #[arg(long)]
        html: Option<PathBuf>,
        /// Guarda el ranking como tarjeta PNG en esta ruta.
        #[arg(long)]
        image: Option<PathBuf>,
        /// Descarta pantallas de carga, menus y tarjetas de titulo.
        #[arg(long)]
        skip_loading: bool,
    },
    /// Detecta pantallas de carga y menus en una carpeta de capturas.
    Frames {
        /// Carpeta con capturas, o capturas sueltas.
        paths: Vec<PathBuf>,
        /// Escribe el informe JSON en esta ruta.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Imprime el veredicto como JSON en stdout.
        #[arg(long)]
        json: bool,
    },
    /// Genera una sola imagen con el informe de varios proyectos.
    Resumen {
        /// JSON escrito por `score`.
        score: PathBuf,
        /// Ruta de la tarjeta PNG.
        #[arg(long)]
        out: PathBuf,
        /// Titulo de la tarjeta.
        #[arg(long)]
        title: Option<String>,
        /// Subtitulo de la tarjeta.
        #[arg(long)]
        subtitle: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum KelvaroqAction {
    /// Lista las capturas de una corrida.
    Shots {
        /// Id de la corrida, por ejemplo `run:20261216-101500`.
        run: String,
        /// Ruta de `kelvaroq-cli.exe`; si falta se busca en el sistema.
        #[arg(long)]
        cli: Option<PathBuf>,
        /// Directorio donde guardar las capturas como PNG.
        #[arg(long)]
        out_dir: Option<PathBuf>,
    },
    /// Descarga las capturas de dos corridas y las compara.
    Compare {
        /// Corrida A.
        run_a: String,
        /// Corrida B.
        run_b: String,
        #[arg(long)]
        cli: Option<PathBuf>,
        /// Directorio donde escribir metricas, PNG e informes.
        #[arg(long)]
        out_dir: Option<PathBuf>,
        /// Ancho maximo solicitado a `get_shot` (160 a 1568).
        #[arg(long, default_value_t = 1568)]
        max_width: u32,
        /// Umbral de diferencia por canal para contar un pixel como cambiado.
        #[arg(long, default_value_t = 2)]
        threshold: u8,
        /// Factor de amplificacion del mapa de diferencia.
        #[arg(long, default_value_t = 8)]
        gain: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_es_valida() {
        Cli::command().debug_assert();
    }

    #[test]
    fn compare_acepta_umbral_y_salida() {
        let cli = Cli::try_parse_from([
            "gfxcompare",
            "compare",
            "a.png",
            "b.png",
            "--threshold",
            "4",
            "--out-dir",
            "salida",
        ])
        .unwrap();
        match cli.command {
            Some(Command::Compare {
                threshold, out_dir, ..
            }) => {
                assert_eq!(threshold, 4);
                assert_eq!(out_dir.unwrap().to_string_lossy(), "salida");
            }
            _ => panic!("subcomando inesperado"),
        }
    }

    #[test]
    fn scan_exige_raiz() {
        assert!(Cli::try_parse_from(["gfxcompare", "scan"]).is_err());
    }

    #[test]
    fn kelvaroq_compare_acepta_dos_corridas() {
        let cli = Cli::try_parse_from([
            "gfxcompare",
            "kelvaroq",
            "compare",
            "run:20261216-101500",
            "run:20261216-111500",
            "--max-width",
            "1280",
        ])
        .unwrap();
        match cli.command {
            Some(Command::Kelvaroq {
                action:
                    KelvaroqAction::Compare {
                        run_a,
                        run_b,
                        max_width,
                        ..
                    },
            }) => {
                assert_eq!(run_a, "run:20261216-101500");
                assert_eq!(run_b, "run:20261216-111500");
                assert_eq!(max_width, 1280);
            }
            _ => panic!("subcomando inesperado"),
        }
    }

    #[test]
    fn kelvaroq_shots_exige_corrida() {
        assert!(Cli::try_parse_from(["gfxcompare", "kelvaroq", "shots"]).is_err());
    }
}
