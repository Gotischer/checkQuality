//! Cliente MCP por stdio: JSON-RPC 2.0, un mensaje por linea.
//!
//! El servidor de kelvaroq no abre red ni ficheros: cada herramienta ejecuta un
//! comando del lanzador. Aqui solo se habla el protocolo y se leen las capturas.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

/// Version de protocolo mas reciente que anuncia la guia de kelvaroq.
pub const PROTOCOL_VERSION: &str = "2025-06-18";

#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Text(String),
    Image { mime_type: String, data: String },
    Other(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolError {
    pub code: Option<i64>,
    pub reason_id: Option<String>,
    pub message: String,
}

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.reason_id, self.code) {
            (Some(r), Some(c)) => write!(f, "{} (codigo {c}, motivo {r})", self.message),
            (Some(r), None) => write!(f, "{} (motivo {r})", self.message),
            (None, Some(c)) => write!(f, "{} (codigo {c})", self.message),
            (None, None) => write!(f, "{}", self.message),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ToolResult {
    pub is_error: bool,
    pub content: Vec<Content>,
    pub structured: Option<Value>,
    pub error: Option<ToolError>,
}

impl ToolResult {
    /// Texto concatenado de los bloques de texto.
    pub fn text(&self) -> String {
        self.content
            .iter()
            .filter_map(|c| match c {
                Content::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Primer bloque de imagen.
    pub fn first_image(&self) -> Option<(&str, &str)> {
        self.content.iter().find_map(|c| match c {
            Content::Image { mime_type, data } => Some((mime_type.as_str(), data.as_str())),
            _ => None,
        })
    }

    /// Convierte un resultado de error en `Err` legible.
    pub fn into_result(self) -> Result<ToolResult, String> {
        if self.is_error {
            let err = self.error.clone().unwrap_or(ToolError {
                code: None,
                reason_id: None,
                message: "el servidor MCP devolvio un error sin detalle".to_string(),
            });
            Err(err.to_string())
        } else {
            Ok(self)
        }
    }
}

fn parse_tool_result(result: &Value) -> ToolResult {
    let is_error = result
        .get("isError")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let mut content = Vec::new();
    if let Some(items) = result.get("content").and_then(|v| v.as_array()) {
        for item in items {
            let kind = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
            match kind {
                "text" => content.push(Content::Text(
                    item.get("text")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )),
                "image" => content.push(Content::Image {
                    mime_type: item
                        .get("mimeType")
                        .and_then(|v| v.as_str())
                        .unwrap_or("image/jpeg")
                        .to_string(),
                    data: item
                        .get("data")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                }),
                other => content.push(Content::Other(other.to_string())),
            }
        }
    }
    let error = if is_error {
        Some(extract_error(result, &content))
    } else {
        None
    };
    ToolResult {
        is_error,
        content,
        structured: result.get("structuredContent").cloned(),
        error,
    }
}

fn extract_error(result: &Value, content: &[Content]) -> ToolError {
    let candidate = result
        .get("structuredContent")
        .cloned()
        .or_else(|| {
            content.iter().find_map(|c| match c {
                Content::Text(t) => serde_json::from_str::<Value>(t).ok(),
                _ => None,
            })
        })
        .unwrap_or(Value::Null);
    ToolError {
        code: candidate.get("code").and_then(|v| v.as_i64()),
        reason_id: candidate
            .get("reason_id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        message: candidate
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("el servidor MCP devolvio un error")
            .to_string(),
    }
}

/// Sesion JSON-RPC sobre un lector y un escritor cualesquiera.
pub struct Session<R: BufRead, W: Write> {
    reader: R,
    writer: W,
    next_id: u64,
}

impl<R: BufRead, W: Write> Session<R, W> {
    pub fn new(reader: R, writer: W) -> Self {
        Self {
            reader,
            writer,
            next_id: 1,
        }
    }

    fn send(&mut self, msg: &Value) -> Result<(), String> {
        let line = serde_json::to_string(msg).map_err(|e| e.to_string())?;
        self.writer
            .write_all(line.as_bytes())
            .and_then(|_| self.writer.write_all(b"\n"))
            .and_then(|_| self.writer.flush())
            .map_err(|e| format!("no se pudo escribir al servidor MCP: {e}"))
    }

    fn read_message(&mut self) -> Result<Value, String> {
        loop {
            let mut line = String::new();
            let n = self
                .reader
                .read_line(&mut line)
                .map_err(|e| format!("no se pudo leer del servidor MCP: {e}"))?;
            if n == 0 {
                return Err("el servidor MCP cerro la conexion".to_string());
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            return serde_json::from_str(trimmed)
                .map_err(|e| format!("respuesta MCP que no es JSON: {e}"));
        }
    }

    /// Envia una peticion y espera la respuesta con su mismo id.
    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        loop {
            let msg = self.read_message()?;
            if msg.get("id").and_then(|v| v.as_u64()) != Some(id) {
                continue;
            }
            if let Some(err) = msg.get("error") {
                let message = err
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("error JSON-RPC");
                let code = err.get("code").and_then(|v| v.as_i64()).unwrap_or(0);
                return Err(format!("{method}: {message} (codigo {code})"));
            }
            return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    /// Handshake: `initialize` y la notificacion `initialized`.
    pub fn initialize(&mut self) -> Result<Value, String> {
        let result = self.request(
            "initialize",
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "gfxcompare", "version": env!("CARGO_PKG_VERSION")}
            }),
        )?;
        self.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok(result)
    }

    /// Invoca una herramienta y devuelve su resultado tal cual.
    pub fn call_tool(&mut self, name: &str, args: Value) -> Result<ToolResult, String> {
        let result = self.request("tools/call", json!({"name": name, "arguments": args}))?;
        Ok(parse_tool_result(&result))
    }
}

/// Servidor MCP lanzado como proceso hijo.
pub struct Process {
    child: Child,
    pub session: Session<BufReader<ChildStdout>, ChildStdin>,
}

impl Process {
    /// Lanza `<cli> mcp` y devuelve la sesion ya conectada al protocolo.
    pub fn spawn(cli: &Path) -> Result<Self, String> {
        let mut command = Command::new(cli);
        command
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Sin consola propia: el servidor no debe abrir ni heredar una ventana.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command
            .spawn()
            .map_err(|e| format!("no se pudo iniciar {} mcp: {e}", cli.display()))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "el servidor MCP no expone stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "el servidor MCP no expone stdout".to_string())?;
        let mut process = Self {
            child,
            session: Session::new(BufReader::new(stdout), stdin),
        };
        process.session.initialize()?;
        Ok(process)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn session_with(replies: &[&str]) -> Session<Cursor<Vec<u8>>, Vec<u8>> {
        let input = replies.join("\n") + "\n";
        Session::new(Cursor::new(input.into_bytes()), Vec::new())
    }

    #[test]
    fn request_ignora_notificaciones_y_devuelve_su_id() {
        let mut s = session_with(&[
            r#"{"jsonrpc":"2.0","method":"notifications/progress","params":{}}"#,
            r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#,
        ]);
        let r = s.request("ping", json!({})).unwrap();
        assert_eq!(r["ok"], true);
    }

    #[test]
    fn request_propaga_error_jsonrpc() {
        let mut s = session_with(&[
            r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"unknown method"}}"#,
        ]);
        let err = s.request("nope", json!({})).unwrap_err();
        assert!(err.contains("unknown method"), "{err}");
        assert!(err.contains("-32601"), "{err}");
    }

    #[test]
    fn conexion_cerrada_da_error_legible() {
        let mut s = session_with(&[]);
        let err = s.request("ping", json!({})).unwrap_err();
        assert!(err.contains("cerro la conexion"), "{err}");
    }

    #[test]
    fn initialize_envia_version_de_protocolo() {
        let mut s = session_with(&[
            r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}"#,
        ]);
        let r = s.initialize().unwrap();
        assert_eq!(r["protocolVersion"], PROTOCOL_VERSION);
        let written = String::from_utf8(s.writer.clone()).unwrap();
        assert!(written.contains("\"initialize\""));
        assert!(written.contains("notifications/initialized"));
        assert!(written.contains("gfxcompare"));
    }

    #[test]
    fn call_tool_lee_texto_e_imagen() {
        let mut s = session_with(&[
            r#"{"jsonrpc":"2.0","id":1,"result":{"isError":false,"content":[{"type":"text","text":"hola"},{"type":"image","mimeType":"image/jpeg","data":"AAAA"}]}}"#,
        ]);
        let r = s.call_tool("get_shot", json!({"id":"run:1"})).unwrap();
        assert!(!r.is_error);
        assert_eq!(r.text(), "hola");
        assert_eq!(r.first_image(), Some(("image/jpeg", "AAAA")));
    }

    #[test]
    fn call_tool_extrae_codigo_y_motivo_del_error() {
        let mut s = session_with(&[
            r#"{"jsonrpc":"2.0","id":1,"result":{"isError":true,"content":[{"type":"text","text":"{\"code\":7,\"reason_id\":\"consent_refused\",\"message\":\"capturas no permitidas\"}"}]}}"#,
        ]);
        let r = s.call_tool("get_shot", json!({})).unwrap();
        assert!(r.is_error);
        let err = r.into_result().unwrap_err();
        assert!(err.contains("capturas no permitidas"), "{err}");
        assert!(err.contains("consent_refused"), "{err}");
        assert!(err.contains("codigo 7"), "{err}");
    }

    #[test]
    fn resultado_correcto_pasa_por_into_result() {
        let mut s =
            session_with(&[r#"{"jsonrpc":"2.0","id":1,"result":{"isError":false,"content":[]}}"#]);
        let r = s.call_tool("list_shots", json!({})).unwrap();
        assert!(r.into_result().is_ok());
    }
}
