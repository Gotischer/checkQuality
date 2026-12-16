//! Pruebas de la integracion kelvaroq: servidor MCP falso como proceso real.

use base64::Engine;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_gfxcompare")
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gfxcompare_kelvaroq_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn jpeg_b64(r: u8, g: u8, b: u8) -> String {
    let img = image::RgbImage::from_raw(4, 4, (0..16).flat_map(|_| [r, g, b]).collect()).unwrap();
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut buf, image::ImageFormat::Jpeg)
        .unwrap();
    base64::engine::general_purpose::STANDARD.encode(buf.into_inner())
}

const SCRIPT: &str = r#"import sys, json
SHOT_A = "__SHOT_A__"
SHOT_B = "__SHOT_B__"
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    mid = msg.get("id")
    if mid is None:
        continue
    method = msg.get("method")
    if method == "initialize":
        res = {"protocolVersion": "2025-06-18", "capabilities": {}, "serverInfo": {"name": "fake", "version": "0"}}
    elif method == "tools/call":
        name = msg["params"]["name"]
        args = msg["params"].get("arguments", {})
        if name == "list_shots":
            shots = [{"name": "z1h0p0", "zone": 1, "hour": 0, "point": 0},
                     {"name": "z2h0p0", "zone": 2, "hour": 0, "point": 0}]
            res = {"content": [{"type": "text", "text": json.dumps({"shots": shots})}], "isError": False}
        elif name == "get_shot":
            data = SHOT_B if args.get("id") == "run:20261216-111500" else SHOT_A
            res = {"content": [{"type": "image", "mimeType": "image/jpeg", "data": data}], "isError": False}
        else:
            res = {"content": [], "isError": False}
    else:
        res = {}
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": mid, "result": res}) + "\n")
    sys.stdout.flush()
"#;

fn fake_cli(dir: &Path) -> PathBuf {
    let script = dir.join("fake_mcp.py");
    let body = SCRIPT
        .replace("__SHOT_A__", &jpeg_b64(200, 30, 30))
        .replace("__SHOT_B__", &jpeg_b64(30, 30, 200));
    std::fs::write(&script, body).unwrap();
    let cmd = dir.join("fake_kelvaroq.cmd");
    std::fs::write(
        &cmd,
        format!("@echo off\r\npython \"{}\"\r\n", script.display()),
    )
    .unwrap();
    cmd
}

#[test]
fn shots_descarga_capturas_como_png() {
    let dir = temp_dir("shots");
    let cli = fake_cli(&dir);
    let out = dir.join("capturas");

    let output = Command::new(bin())
        .args(["kelvaroq", "shots", "run:20261216-101500", "--cli"])
        .arg(&cli)
        .arg("--out-dir")
        .arg(&out)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "stdout: {stdout}");
    assert!(out.join("z1h0p0.png").exists(), "falta z1h0p0.png");
    assert!(out.join("z2h0p0.png").exists(), "falta z2h0p0.png");
    assert!(stdout.contains("z1h0p0"), "{stdout}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn compare_empareja_y_mide_dos_corridas() {
    let dir = temp_dir("compare");
    let cli = fake_cli(&dir);
    let out = dir.join("salida");

    let output = Command::new(bin())
        .args([
            "kelvaroq",
            "compare",
            "run:20261216-101500",
            "run:20261216-111500",
            "--cli",
        ])
        .arg(&cli)
        .arg("--out-dir")
        .arg(&out)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "stdout: {stdout}");
    assert!(stdout.contains("2 capturas emparejadas"), "{stdout}");

    for shot in ["z1h0p0", "z2h0p0"] {
        let sub = out.join(shot);
        for name in [
            "diff.png",
            "heatmap.png",
            "montage.png",
            "metrics.json",
            "informe.md",
        ] {
            assert!(sub.join(name).exists(), "falta {shot}/{name}");
        }
        let m: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(sub.join("metrics.json")).unwrap())
                .unwrap();
        assert!(
            m["ssim"].as_f64().unwrap() < 1.0,
            "las capturas deben diferir"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sin_cli_falla_con_mensaje_util_y_no_rompe_el_resto() {
    let dir = temp_dir("sin_cli");
    let output = Command::new(bin())
        .args(["kelvaroq", "shots", "run:20261216-101500", "--cli"])
        .arg(dir.join("no_existe.exe"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("no existe"), "stderr: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn servidor_que_cierra_da_error_legible() {
    let dir = temp_dir("cierra");
    let cmd = dir.join("mudo.cmd");
    std::fs::write(&cmd, "@echo off\r\nexit /b 0\r\n").unwrap();
    let output = Command::new(bin())
        .args(["kelvaroq", "shots", "run:20261216-101500", "--cli"])
        .arg(&cmd)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("cerro la conexion"), "stderr: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}
