//! Shared helpers: errors with exit codes, tool lookup on PATH, process runs, path display.

use std::env;
use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// Exit code for a runtime failure.
pub const EXIT_FAIL: u8 = 1;
/// Exit code for a usage error (bad argument or target).
pub const EXIT_USAGE: u8 = 2;
/// Exit code when the requested feature cannot run on this host (for example iOS tools on Linux).
pub const EXIT_UNSUPPORTED: u8 = 3;

/// Error with a process exit code. `main` prints `message` to stderr and exits with `code`.
#[derive(Debug, Clone)]
pub struct CliError {
    pub code: u8,
    pub message: String,
}

impl CliError {
    pub fn new(code: u8, message: impl Into<String>) -> Self {
        CliError { code, message: message.into() }
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self::new(EXIT_FAIL, message)
    }

    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(EXIT_USAGE, message)
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(EXIT_UNSUPPORTED, message)
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for CliError {}

/// Operating system name as reported by Rust (`linux`, `macos`, `windows`).
pub fn host_os() -> &'static str {
    env::consts::OS
}

/// Host CPU architecture (`x86_64`, `aarch64`, ...).
pub fn host_arch() -> &'static str {
    env::consts::ARCH
}

/// True when the current host is macOS (where Xcode and the iOS simulator can run).
pub fn is_macos() -> bool {
    cfg!(target_os = "macos")
}

/// User home directory: `$HOME`, else `$USERPROFILE`, else `.`.
pub fn home_dir() -> PathBuf {
    for var in ["HOME", "USERPROFILE"] {
        if let Some(v) = env::var_os(var) {
            if !v.is_empty() {
                return PathBuf::from(v);
            }
        }
    }
    PathBuf::from(".")
}

/// Shorten an absolute path under the home directory to `~/...` for display.
pub fn display_path(path: &Path) -> String {
    let home = home_dir();
    if let Ok(rest) = path.strip_prefix(&home) {
        if rest.as_os_str().is_empty() {
            return "~".to_string();
        }
        return format!("~/{}", rest.display());
    }
    path.display().to_string()
}

/// Seconds since the Unix epoch.
pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// True when `path` is a file the current user can execute.
pub fn is_executable(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Find an executable on `PATH`. Absolute or relative paths are checked directly.
pub fn which(bin: &str) -> Option<PathBuf> {
    let p = Path::new(bin);
    if p.components().count() > 1 {
        return if is_executable(p) { Some(p.to_path_buf()) } else { None };
    }
    let paths = env::var_os("PATH")?;
    for dir in env::split_paths(&paths) {
        let cand = dir.join(bin);
        if is_executable(&cand) {
            return Some(cand);
        }
    }
    None
}

/// Find the first existing candidate path; fall back to `which(name)`.
pub fn first_existing(candidates: &[PathBuf], name: &str) -> Option<PathBuf> {
    for c in candidates {
        if c.is_file() {
            return Some(c.clone());
        }
    }
    which(name)
}

/// Run a tool and capture its output (does not fail on a non-zero exit status).
pub fn run_capture(program: &Path, args: &[&str]) -> Result<Output, CliError> {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| CliError::failed(format!("cannot run {}: {e}", display_path(program))))
}

/// Run a tool, inheriting stdio, and return its exit status. Spawn errors become `CliError`.
pub fn run_inherit(program: &Path, args: &[String]) -> Result<std::process::ExitStatus, CliError> {
    Command::new(program)
        .args(args)
        .status()
        .map_err(|e| CliError::failed(format!("cannot run {}: {e}", display_path(program))))
}

/// Run a tool in `dir`, inheriting stdio.
pub fn run_inherit_in(dir: &Path, program: &Path, args: &[String]) -> Result<std::process::ExitStatus, CliError> {
    Command::new(program)
        .current_dir(dir)
        .args(args)
        .status()
        .map_err(|e| CliError::failed(format!("cannot run {} in {}: {e}", display_path(program), dir.display())))
}

/// stdin-null, piped-stdout command helper for probes that expect text.
pub fn run_text(program: &Path, args: &[&str]) -> Option<String> {
    let out = run_capture(program, args).ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        None
    }
}

/// POSIX single-quote a string so it can be printed as a copy-pasteable command word.
pub fn shell_quote(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=@%+,".contains(c)) {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Render an argv vector as one printable shell line (display only; nothing is passed to `sh`).
pub fn format_command(program: &Path, args: &[String]) -> String {
    let mut parts = vec![shell_quote(&program.display().to_string())];
    parts.extend(args.iter().map(|a| shell_quote(a)));
    parts.join(" ")
}

/// True when a `/dev/kvm` device node is present and read/write for this user.
pub fn kvm_available() -> bool {
    Path::new("/dev/kvm").metadata().is_ok()
        && std::fs::OpenOptions::new().read(true).write(true).open("/dev/kvm").is_ok()
}

/// Join an optional serial flag into an adb-style argv prefix (`["-s", serial]`).
pub fn serial_args(serial: Option<&str>) -> Vec<String> {
    match serial {
        Some(s) if !s.is_empty() => vec!["-s".to_string(), s.to_string()],
        _ => Vec::new(),
    }
}

/// Convert a string list to `&str` slices for `run_capture`.
pub fn as_strs(args: &[String]) -> Vec<&str> {
    args.iter().map(|s| s.as_str()).collect()
}

/// Check that a value is safe to use as a single file-name component (no path traversal).
pub fn safe_name(name: &str) -> bool {
    if name.is_empty() || name.starts_with('-') || name.starts_with('.') {
        return false;
    }
    name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

/// Helper for tests and tools: join an OsStr list into a readable string.
pub fn join_os<'a>(parts: impl IntoIterator<Item = &'a OsStr>) -> String {
    parts.into_iter().map(|s| s.to_string_lossy()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_quote_leaves_plain_words_alone() {
        assert_eq!(shell_quote("aarch64-linux-android"), "aarch64-linux-android");
        assert_eq!(shell_quote("/tmp/a.qcow2"), "/tmp/a.qcow2");
        assert_eq!(shell_quote("hello world"), "'hello world'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn display_path_shortens_home() {
        let home = home_dir();
        assert_eq!(display_path(&home.join("Android/Sdk")), "~/Android/Sdk");
        assert_eq!(display_path(Path::new("/opt/other")), "/opt/other");
    }

    #[test]
    fn safe_name_rejects_traversal() {
        assert!(safe_name("ubuntu-24.04_vm"));
        assert!(!safe_name("../escape"));
        assert!(!safe_name("-flag"));
        assert!(!safe_name(".hidden"));
        assert!(!safe_name("has space"));
        assert!(!safe_name(""));
    }

    #[test]
    fn serial_args_prefix() {
        assert_eq!(serial_args(None), Vec::<String>::new());
        assert_eq!(serial_args(Some("emulator-5554")), vec!["-s", "emulator-5554"]);
    }
}
