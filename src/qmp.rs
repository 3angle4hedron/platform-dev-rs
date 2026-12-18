//! Minimal QMP (QEMU Machine Protocol) client over a Unix socket.
//!
//! QMP is newline-delimited JSON. A fresh connection receives a greeting, then the client sends
//! `qmp_capabilities` before any other command. This module builds the request objects as pure
//! functions (unit-tested) and talks to the socket with `std::os::unix::net::UnixStream` — no
//! external client library or `socat` shell-out.

use serde_json::{json, Value};

#[cfg(not(unix))]
use crate::tools::CliError;
#[cfg(not(unix))]
use std::path::Path;

/// One parsed QMP message line.
#[derive(Debug, Clone, PartialEq)]
pub enum QmpReply {
    Greeting(Value),
    Event(Value),
    Ok(Value),
    Error(String),
}

/// `{"execute":"qmp_capabilities"}`.
pub fn capabilities_cmd() -> Value {
    json!({"execute": "qmp_capabilities"})
}

/// PNG screendump request for the VM display (`format` is supported by QEMU 5.0+).
pub fn screendump_cmd(filename: &str) -> Value {
    json!({"execute": "screendump", "arguments": {"filename": filename, "format": "png"}})
}

/// Ask the guest to power down through ACPI (`system_powerdown`).
pub fn system_powerdown_cmd() -> Value {
    json!({"execute": "system_powerdown"})
}

/// Quit QEMU immediately (used only as a last resort).
pub fn quit_cmd() -> Value {
    json!({"execute": "quit"})
}

/// Run a program inside the guest through `qemu-guest-agent` (`guest-exec`).
pub fn guest_exec_cmd(path: &str, args: &[String]) -> Value {
    json!({
        "execute": "guest-exec",
        "arguments": {"path": path, "arg": args, "capture-output": true}
    })
}

/// Poll a `guest-exec` process started earlier.
pub fn guest_exec_status_cmd(pid: i64) -> Value {
    json!({"execute": "guest-exec-status", "arguments": {"pid": pid}})
}

/// Parse one QMP JSON line into a [`QmpReply`].
pub fn parse_line(line: &str) -> Result<QmpReply, String> {
    let v: Value = serde_json::from_str(line.trim()).map_err(|e| format!("invalid QMP JSON: {e}"))?;
    if let Some(err) = v.get("error") {
        let desc = err
            .get("desc")
            .and_then(Value::as_str)
            .or_else(|| err.get("class").and_then(Value::as_str))
            .unwrap_or("unknown QMP error");
        return Ok(QmpReply::Error(desc.to_string()));
    }
    if let Some(ret) = v.get("return") {
        return Ok(QmpReply::Ok(ret.clone()));
    }
    if v.get("event").is_some() {
        return Ok(QmpReply::Event(v));
    }
    if v.get("QMP").is_some() {
        return Ok(QmpReply::Greeting(v));
    }
    Err(format!("unrecognized QMP message: {line}"))
}

/// Result of polling `guest-exec-status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestExecStatus {
    pub exited: bool,
    pub exitcode: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// PID returned by `guest-exec`.
pub fn parse_guest_exec_pid(v: &Value) -> Option<i64> {
    v.get("pid").and_then(Value::as_i64)
}

/// Decode a `guest-exec-status` return object, including its base64 output fields.
pub fn parse_guest_exec_status(v: &Value) -> GuestExecStatus {
    let exited = v.get("exited").and_then(Value::as_bool).unwrap_or(false);
    let exitcode = v.get("exitcode").and_then(Value::as_i64).and_then(|c| i32::try_from(c).ok());
    let decode = |key: &str| v.get(key).and_then(Value::as_str).and_then(base64_decode).unwrap_or_default();
    GuestExecStatus { exited, exitcode, stdout: decode("out-data"), stderr: decode("err-data") }
}

/// Standard base64 decoder (padding optional, whitespace ignored). No external crate.
pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32;
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(unix)]
mod unix {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;
    use std::path::Path;
    use std::time::Duration;

    use serde_json::Value;

    use super::{capabilities_cmd, parse_line, QmpReply};
    use crate::tools::CliError;

    /// Blocking QMP connection with the capability handshake already done.
    pub struct QmpClient {
        writer: UnixStream,
        reader: BufReader<UnixStream>,
        greeting: Value,
    }

    impl QmpClient {
        /// Connect to a QMP unix socket, read the greeting and negotiate capabilities.
        pub fn connect(path: &Path) -> Result<Self, CliError> {
            let stream = UnixStream::connect(path)
                .map_err(|e| CliError::failed(format!("cannot connect to QMP socket {}: {e}", path.display())))?;
            let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
            let writer = stream
                .try_clone()
                .map_err(|e| CliError::failed(format!("cannot clone QMP socket {}: {e}", path.display())))?;
            let mut client = QmpClient { writer, reader: BufReader::new(stream), greeting: Value::Null };
            let line = client.read_line()?;
            match parse_line(&line).map_err(CliError::failed)? {
                QmpReply::Greeting(v) => client.greeting = v,
                other => {
                    return Err(CliError::failed(format!(
                        "unexpected first QMP message from {}: {other:?}",
                        path.display()
                    )))
                }
            }
            client.send(&capabilities_cmd())?;
            client.wait_response()?;
            Ok(client)
        }

        /// The QMP greeting object (`QMP: {version, capabilities}`).
        pub fn greeting(&self) -> &Value {
            &self.greeting
        }

        fn read_line(&mut self) -> Result<String, CliError> {
            let mut line = String::new();
            let n = self.reader.read_line(&mut line).map_err(|e| CliError::failed(format!("QMP read failed: {e}")))?;
            if n == 0 {
                return Err(CliError::failed("QMP connection closed by QEMU"));
            }
            Ok(line)
        }

        fn send(&mut self, v: &Value) -> Result<(), CliError> {
            let mut line = v.to_string();
            line.push('\n');
            self.writer
                .write_all(line.as_bytes())
                .and_then(|_| self.writer.flush())
                .map_err(|e| CliError::failed(format!("QMP write failed: {e}")))
        }

        fn wait_response(&mut self) -> Result<Value, CliError> {
            loop {
                let line = self.read_line()?;
                match parse_line(&line).map_err(CliError::failed)? {
                    QmpReply::Event(_) | QmpReply::Greeting(_) => continue,
                    QmpReply::Ok(v) => return Ok(v),
                    QmpReply::Error(desc) => return Err(CliError::failed(format!("QMP error: {desc}"))),
                }
            }
        }

        /// Send one command and return its `return` value, skipping asynchronous events.
        pub fn command(&mut self, cmd: &Value) -> Result<Value, CliError> {
            self.send(cmd)?;
            self.wait_response()
        }
    }
}

#[cfg(unix)]
pub use unix::QmpClient;

/// Stub so the crate still builds on hosts without Unix domain sockets.
#[cfg(not(unix))]
pub struct QmpClient;

#[cfg(not(unix))]
impl QmpClient {
    pub fn connect(_path: &Path) -> Result<Self, CliError> {
        Err(CliError::unsupported("QMP requires a Unix socket (Linux or macOS host)"))
    }

    pub fn greeting(&self) -> &Value {
        &Value::Null
    }

    pub fn command(&mut self, _cmd: &Value) -> Result<Value, CliError> {
        Err(CliError::unsupported("QMP requires a Unix socket (Linux or macOS host)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_builders_have_expected_shape() {
        assert_eq!(capabilities_cmd(), json!({"execute": "qmp_capabilities"}));
        assert_eq!(system_powerdown_cmd(), json!({"execute": "system_powerdown"}));
        assert_eq!(quit_cmd(), json!({"execute": "quit"}));
        let sd = screendump_cmd("/tmp/shot.png");
        assert_eq!(sd["execute"], "screendump");
        assert_eq!(sd["arguments"]["filename"], "/tmp/shot.png");
        assert_eq!(sd["arguments"]["format"], "png");
        let ge = guest_exec_cmd("C:\\app.exe", &["--version".to_string()]);
        assert_eq!(ge["execute"], "guest-exec");
        assert_eq!(ge["arguments"]["path"], "C:\\app.exe");
        assert_eq!(ge["arguments"]["arg"], json!(["--version"]));
        assert_eq!(ge["arguments"]["capture-output"], true);
        assert_eq!(guest_exec_status_cmd(42), json!({"execute": "guest-exec-status", "arguments": {"pid": 42}}));
    }

    #[test]
    fn parses_greeting_return_error_event() {
        assert!(matches!(parse_line(r#"{"QMP":{"version":{"qemu":{"major":8}}}}"#), Ok(QmpReply::Greeting(_))));
        assert_eq!(parse_line(r#"{"return":{}}"#).unwrap(), QmpReply::Ok(json!({})));
        assert_eq!(parse_line(r#"{"return":null}"#).unwrap(), QmpReply::Ok(Value::Null));
        assert_eq!(
            parse_line(r#"{"error":{"class":"CommandNotFound","desc":"bad command"}}"#).unwrap(),
            QmpReply::Error("bad command".to_string())
        );
        assert!(matches!(parse_line(r#"{"event":"SHUTDOWN","data":{}}"#), Ok(QmpReply::Event(_))));
        assert!(parse_line("not json").is_err());
        assert!(parse_line(r#"{"foo":1}"#).is_err());
    }

    #[test]
    fn base64_decode_handles_guest_output() {
        assert_eq!(base64_decode("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(base64_decode("aGVsbG8K").unwrap(), b"hello\n");
        assert_eq!(base64_decode("").unwrap(), b"");
        assert!(base64_decode("not*base64").is_none());
    }

    #[test]
    fn parses_guest_exec_pid_and_status() {
        assert_eq!(parse_guest_exec_pid(&json!({"pid": 1234})), Some(1234));
        let st = parse_guest_exec_status(&json!({
            "exited": true,
            "exitcode": 0,
            "out-data": "aGVsbG8K",
            "err-data": "d2Fybgo="
        }));
        assert!(st.exited);
        assert_eq!(st.exitcode, Some(0));
        assert_eq!(st.stdout, b"hello\n");
        assert_eq!(st.stderr, b"warn\n");
        let running = parse_guest_exec_status(&json!({}));
        assert!(!running.exited);
        assert_eq!(running.exitcode, None);
        assert!(running.stdout.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn qmp_client_handshakes_and_screendumps() {
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::net::UnixListener;

        let dir = std::env::temp_dir().join(format!("platform-dev-qmp-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("qmp.sock");
        let shot = dir.join("shot.png");
        let shot_for_server = shot.clone();
        let listener = UnixListener::bind(&sock).unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut writer = stream.try_clone().unwrap();
            let mut reader = BufReader::new(stream);
            // greeting
            writer
                .write_all(b"{\"QMP\":{\"version\":{\"qemu\":{\"major\":8,\"minor\":2}},\"capabilities\":[]}}\n")
                .unwrap();
            writer.flush().unwrap();
            let mut seen_caps = false;
            for _ in 0..2 {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 {
                    break;
                }
                let v: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
                match v["execute"].as_str().unwrap() {
                    "qmp_capabilities" => {
                        seen_caps = true;
                        writer.write_all(b"{\"return\":{}}\n").unwrap();
                    }
                    "screendump" => {
                        // emit an event first; the client must skip it
                        writer.write_all(b"{\"event\":\"RESET\"}\n").unwrap();
                        let path = v["arguments"]["filename"].as_str().unwrap().to_string();
                        let mut f = std::fs::File::create(&path).unwrap();
                        f.write_all(b"\x89PNG\r\n\x1a\nfakepng").unwrap();
                        writer.write_all(b"{\"return\":{}}\n").unwrap();
                    }
                    _ => writer.write_all(b"{\"error\":{\"class\":\"GenericError\",\"desc\":\"nope\"}}\n").unwrap(),
                }
                writer.flush().unwrap();
            }
            assert!(seen_caps);
            let _ = shot_for_server;
        });
        let mut client = QmpClient::connect(&sock).unwrap();
        assert!(client.greeting().get("QMP").is_some());
        let ret = client.command(&screendump_cmd(&shot.display().to_string())).unwrap();
        assert_eq!(ret, json!({}));
        server.join().unwrap();
        let bytes = std::fs::read(&shot).unwrap();
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
