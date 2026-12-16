//! Menu interactivo: se abre al ejecutar el binario sin argumentos.

use gfxcompare::ux::MenuChoice;
use std::io::{BufRead, Write};
use std::path::PathBuf;

fn ask(prompt: &str, default: &str) -> Result<String, String> {
    print!("{prompt}");
    if !default.is_empty() {
        print!(" [{default}]");
    }
    print!(": ");
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .map_err(|e| format!("no se pudo leer la entrada: {e}"))?;
    let value = line.trim().to_string();
    Ok(if value.is_empty() {
        default.to_string()
    } else {
        value
    })
}

fn ask_path(prompt: &str, default: &str) -> Result<PathBuf, String> {
    let value = ask(prompt, default)?;
    if value.is_empty() {
        return Err("hace falta una ruta".to_string());
    }
    Ok(PathBuf::from(value))
}

fn print_menu() {
    println!();
    println!("  gfxcompare — comparacion grafica de larp, vodka y kelvaroq");
    println!("  ---------------------------------------------------------");
    for (n, choice) in [
        (1, MenuChoice::Score),
        (2, MenuChoice::Compare),
        (3, MenuChoice::Fairness),
        (4, MenuChoice::Plan),
        (5, MenuChoice::KelvaroqShots),
        (6, MenuChoice::Scan),
        (7, MenuChoice::Shaders),
        (8, MenuChoice::Frames),
    ] {
        println!("  {n}. {}", choice.label());
    }
    println!("  0. {}", MenuChoice::Quit.label());
    println!();
}

/// Ejecuta el menu hasta que el usuario salga.
pub fn run() -> Result<(), String> {
    loop {
        print_menu();
        print!("Opcion [0]: ");
        std::io::stdout().flush().map_err(|e| e.to_string())?;
        let stdin = std::io::stdin();
        let Some(choice) = read_choice(&mut stdin.lock())? else {
            println!("opcion no valida");
            continue;
        };
        if choice == MenuChoice::Quit {
            println!("hasta luego");
            return Ok(());
        }
        if let Err(err) = dispatch(choice) {
            println!("error: {err}");
        }
        println!();
        let _ = ask("Enter para volver al menu", "");
    }
}

fn dispatch(choice: MenuChoice) -> Result<(), String> {
    match choice {
        MenuChoice::Score => {
            let raw = ask("Capturas separadas por ';'", "")?;
            let images: Vec<PathBuf> = raw
                .split(';')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
            if images.is_empty() {
                return Err("no se indico ninguna captura".to_string());
            }
            let out = ask_path("JSON de salida", "out/score.json")?;
            super::run_score(&images, &[], Some(out), None, None, true)
        }
        MenuChoice::Compare => {
            let a = ask_path("Captura A", "")?;
            let b = ask_path("Captura B", "")?;
            let out = ask_path("Directorio de salida", "out/comparacion")?;
            super::run_compare(
                &a,
                &b,
                super::CompareOptions {
                    threshold: 2,
                    gain: 8,
                    out_dir: Some(out),
                    json: false,
                    normalize: true,
                    image: None,
                },
            )
        }
        MenuChoice::Fairness => {
            let a = ask_path("Ajustes de A (.ini o .json)", "")?;
            let b = ask_path("Ajustes de B (.ini o .json)", "")?;
            super::run_fairness(
                &a,
                &b,
                super::FairnessOptions {
                    name_a: None,
                    name_b: None,
                    out: None,
                    plan: false,
                    interactive: false,
                    apply: false,
                },
            )
        }
        MenuChoice::Plan => {
            let a = ask_path(
                "Ajustes de referencia (kelvaroq .json)",
                "out/kelvaroq_settings.json",
            )?;
            let b = ask_path("Ajustes a igualar (.ini)", "")?;
            super::run_fairness(
                &a,
                &b,
                super::FairnessOptions {
                    name_a: Some("kelvaroq".to_string()),
                    name_b: None,
                    out: None,
                    plan: true,
                    interactive: true,
                    apply: true,
                },
            )
        }
        MenuChoice::KelvaroqShots => {
            let run = ask("Id de la corrida", "")?;
            let out = ask_path("Directorio de capturas", "out/shots")?;
            super::run_kelvaroq(super::KelvaroqAction::Shots {
                run,
                cli: None,
                out_dir: Some(out),
            })
        }
        MenuChoice::Scan => {
            let root = ask_path("Raiz del proyecto", "")?;
            let out = ask_path("JSON de salida", "out/scan.json")?;
            super::run_scan(&root, None, Some(out))
        }
        MenuChoice::Shaders => {
            let a = ask_path("Proyecto A", "")?;
            let b = ask_path("Proyecto B", "")?;
            let out = ask_path("JSON de salida", "out/shaders.json")?;
            super::run_shaders(&a, &b, None, None, Some(out))
        }
        MenuChoice::Frames => {
            let raw = ask("Carpeta o capturas separadas por ';'", "")?;
            let paths: Vec<PathBuf> = raw
                .split(';')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
            if paths.is_empty() {
                return Err("no se indico ninguna ruta".to_string());
            }
            let out = ask_path("JSON de salida", "out/frames.json")?;
            super::run_frames(&paths, Some(out), false)
        }
        MenuChoice::Quit => Ok(()),
    }
}

/// Lee una linea de un lector cualquiera, para pruebas sin consola.
pub fn read_choice<R: BufRead>(reader: &mut R) -> Result<Option<MenuChoice>, String> {
    let mut line = String::new();
    let n = reader
        .read_line(&mut line)
        .map_err(|e| format!("no se pudo leer: {e}"))?;
    if n == 0 {
        return Ok(Some(MenuChoice::Quit));
    }
    Ok(MenuChoice::parse(&line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn read_choice_interpreta_y_termina_en_eof() {
        let mut r = Cursor::new(b"1\n".to_vec());
        assert_eq!(read_choice(&mut r).unwrap(), Some(MenuChoice::Score));
        assert_eq!(read_choice(&mut r).unwrap(), Some(MenuChoice::Quit));
    }

    #[test]
    fn read_choice_devuelve_none_si_no_es_valido() {
        let mut r = Cursor::new(b"zzz\n".to_vec());
        assert_eq!(read_choice(&mut r).unwrap(), None);
    }
}
