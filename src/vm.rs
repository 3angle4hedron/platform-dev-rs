//! Shared QEMU VM storage and lifecycle helpers used by `windows vm` and `apple vm`.
//!
//! Each VM lives in its own directory with a `<name>.json` metadata file (written here), a qcow2
//! disk, `qemu.pid`, `qemu.log`, the QMP unix socket `qmp.sock` and an optional guest-agent socket.
//! Nothing here runs a shell: signals use the `kill` binary (`taskkill` on Windows) with argv, and
//! QMP is plain JSON over a `UnixStream`.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::qmp::{self, QmpClient};
use crate::tools::{self, CliError};

/// PNG signature checked on every screenshot.
pub const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Metadata written next to the disk for one VM.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VmMeta {
    /// Metadata schema version (currently 1).
    pub schema: u32,
    pub name: String,
    /// `windows` or `macos`.
    pub kind: String,
    /// Absolute VM directory (metadata, pidfile, log, QMP socket, disk).
    pub dir: String,
    pub disk: String,
    /// Backing qcow2 for an overlay, if the VM was created from one.
    #[serde(default)]
    pub base: Option<String>,
    /// Installer ISO attached on first boot (Windows / Linux workflow).
    #[serde(default)]
    pub iso: Option<String>,
    /// macOS installer/recovery image supplied by the user.
    #[serde(default)]
    pub installer_image: Option<String>,
    /// OpenCore boot image (qemu2 qcow2) for the macOS orchestrator.
    #[serde(default)]
    pub opencore: Option<String>,
    /// OVMF firmware code / writable vars files for macOS.
    #[serde(default)]
    pub ovmf_code: Option<String>,
    #[serde(default)]
    pub ovmf_vars: Option<String>,
    pub mem_mb: u32,
    pub cpus: u32,
    pub disk_gb: u32,
    /// `vnc` | `gtk` | `none`.
    pub display: String,
    /// VNC port (5900 + display number); default 5901.
    pub vnc_port: u16,
    /// `virtio` or `ide`.
    #[serde(default)]
    pub disk_bus: String,
    /// Host directory exported with `-virtfs ... mount_tag=share`.
    #[serde(default)]
    pub share_dir: Option<String>,
    /// Host port forwarded to guest RDP 3389 when set.
    #[serde(default)]
    pub rdp_port: Option<u16>,
    /// Whether the run attached the virtio-serial guest agent channel.
    #[serde(default)]
    pub guest_agent: bool,
    pub created_unix: u64,
}

impl VmMeta {
    /// Build metadata with the defaults shared by both platforms.
    pub fn new(name: &str, kind: &str, dir: &Path, disk: &Path, mem_mb: u32, cpus: u32, disk_gb: u32) -> VmMeta {
        VmMeta {
            schema: 1,
            name: name.to_string(),
            kind: kind.to_string(),
            dir: dir.display().to_string(),
            disk: disk.display().to_string(),
            base: None,
            iso: None,
            installer_image: None,
            opencore: None,
            ovmf_code: None,
            ovmf_vars: None,
            mem_mb,
            cpus,
            disk_gb,
            display: "vnc".to_string(),
            vnc_port: 5901,
            disk_bus: "virtio".to_string(),
            share_dir: None,
            rdp_port: None,
            guest_agent: false,
            created_unix: tools::now_unix(),
        }
    }
}

/// `<dir>/<name>.json`.
pub fn meta_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.json"))
}

/// Write metadata atomically (temp file + rename) so an interrupted write cannot corrupt it.
pub fn save_meta(dir: &Path, meta: &VmMeta) -> Result<(), CliError> {
    fs::create_dir_all(dir).map_err(|e| CliError::failed(format!("create {}: {e}", dir.display())))?;
    let path = meta_path(dir, &meta.name);
    let tmp = dir.join(format!("{}.json.tmp", meta.name));
    let mut body =
        serde_json::to_string_pretty(meta).map_err(|e| CliError::failed(format!("serialize VM metadata: {e}")))?;
    body.push('\n');
    fs::write(&tmp, body).map_err(|e| CliError::failed(format!("write {}: {e}", tmp.display())))?;
    fs::rename(&tmp, &path).map_err(|e| CliError::failed(format!("rename {}: {e}", tmp.display())))?;
    Ok(())
}

/// Load metadata for `name` from `dir`, verifying the file is for that name.
pub fn load_meta(dir: &Path, name: &str) -> Result<VmMeta, CliError> {
    let path = meta_path(dir, name);
    let meta = load_meta_at(&path)?;
    if meta.name != name {
        return Err(CliError::failed(format!("metadata {} is for VM '{}', not '{}'", path.display(), meta.name, name)));
    }
    Ok(meta)
}

/// Parse one metadata JSON file.
pub fn load_meta_at(path: &Path) -> Result<VmMeta, CliError> {
    let text = fs::read_to_string(path)
        .map_err(|e| CliError::failed(format!("cannot read VM metadata {}: {e}", path.display())))?;
    let meta: VmMeta = serde_json::from_str(&text)
        .map_err(|e| CliError::failed(format!("invalid VM metadata {}: {e}", path.display())))?;
    if meta.schema != 1 {
        return Err(CliError::failed(format!("unsupported VM metadata schema {} in {}", meta.schema, path.display())));
    }
    Ok(meta)
}

/// Scan one level below `root` for VM directories containing `<x>.json` metadata.
pub fn list_metas(root: &Path) -> Vec<VmMeta> {
    let Ok(rd) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out: Vec<VmMeta> = Vec::new();
    for entry in rd.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Ok(inner) = fs::read_dir(&dir) else {
            continue;
        };
        for f in inner.flatten() {
            let path = f.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(meta) = load_meta_at(&path) {
                out.push(meta);
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out.dedup_by(|a, b| a.name == b.name && a.dir == b.dir);
    out
}

/// `<dir>/qemu.pid`.
pub fn pid_path(dir: &Path) -> PathBuf {
    dir.join("qemu.pid")
}

/// `<dir>/qemu.log`.
pub fn log_path(dir: &Path) -> PathBuf {
    dir.join("qemu.log")
}

/// `<dir>/qmp.sock`.
pub fn qmp_path(dir: &Path) -> PathBuf {
    dir.join("qmp.sock")
}

/// `<dir>/qga.sock` (guest agent channel).
pub fn qga_path(dir: &Path) -> PathBuf {
    dir.join("qga.sock")
}

/// True when `pid` is a live process. On Linux a zombie is treated as dead.
pub fn pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        let stat = PathBuf::from(format!("/proc/{pid}/stat"));
        let Ok(text) = fs::read_to_string(stat) else {
            return false;
        };
        // The state letter follows the last ')' of the comm field.
        match text.rsplit_once(')').and_then(|(_, rest)| rest.trim_start().chars().next()) {
            Some('Z') | Some('X') | Some('x') | None => false,
            Some(_) => true,
        }
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(windows)]
    {
        // No `kill` binary on Windows: ask tasklist for the exact PID in CSV form. A missing task
        // prints only `INFO: ...` (no comma-separated PID column), so match the PID column itself.
        let Ok(out) = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        else {
            return false;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        text.lines().any(|line| {
            let cols: Vec<&str> = line.split(',').map(|c| c.trim().trim_matches('"')).collect();
            cols.len() >= 2 && cols[1].parse::<u32>().ok() == Some(pid)
        })
    }
    #[cfg(not(any(unix, windows)))]
    {
        false
    }
}

/// Read the pidfile without checking liveness.
pub fn read_pid(dir: &Path) -> Option<u32> {
    let text = fs::read_to_string(pid_path(dir)).ok()?;
    text.trim().parse::<u32>().ok()
}

/// Write the pidfile for a running QEMU.
pub fn write_pid(dir: &Path, pid: u32) -> Result<(), CliError> {
    fs::write(pid_path(dir), format!("{pid}\n"))
        .map_err(|e| CliError::failed(format!("write {}: {e}", pid_path(dir).display())))
}

/// Remove pidfile if present.
pub fn remove_pid(dir: &Path) {
    let _ = fs::remove_file(pid_path(dir));
}

/// Return the live QEMU pid for the VM in `dir`, removing a stale pidfile if the process is gone.
pub fn running_pid(dir: &Path) -> Option<u32> {
    let pid = read_pid(dir)?;
    if pid_alive(pid) {
        Some(pid)
    } else {
        remove_pid(dir);
        None
    }
}

/// Spawn a process fully detached (own process group, stdio to `log`) and write its pidfile.
/// If it exits within 400 ms the failure is reported with the tail of the log.
pub fn spawn_detached(program: &Path, args: &[String], log: &Path, dir: &Path) -> Result<u32, CliError> {
    if let Some(parent) = log.parent() {
        fs::create_dir_all(parent).map_err(|e| CliError::failed(format!("create {}: {e}", parent.display())))?;
    }
    let mut log_w = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .map_err(|e| CliError::failed(format!("open log {}: {e}", log.display())))?;
    let _ = writeln!(log_w, "--- start {} ---", tools::now_unix());
    let log_e = log_w.try_clone().map_err(|e| CliError::failed(format!("clone log handle: {e}")))?;
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::from(log_w)).stderr(Stdio::from(log_e));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let child =
        cmd.spawn().map_err(|e| CliError::failed(format!("cannot start {}: {e}", tools::display_path(program))))?;
    let pid = child.id();
    write_pid(dir, pid)?;
    thread::sleep(Duration::from_millis(400));
    if !pid_alive(pid) {
        remove_pid(dir);
        let tail = tail_text(log, 2000);
        return Err(CliError::failed(format!(
            "qemu exited immediately (pid {pid}); log {}:\n{}",
            tools::display_path(log),
            tail.trim()
        )));
    }
    Ok(pid)
}

/// Last `max_bytes` of a log file, lossy UTF-8.
pub fn tail_text(path: &Path, max_bytes: usize) -> String {
    let Ok(mut f) = fs::File::open(path) else {
        return String::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0) as usize;
    if len > max_bytes {
        let _ = f.seek_relative((len - max_bytes) as i64);
    }
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).into_owned()
}

fn signal(pid: u32, sig: &str) -> bool {
    let pid_s = pid.to_string();
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("kill");
        c.arg(format!("-{sig}")).arg(&pid_s);
        c
    };
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("taskkill");
        c.arg("/PID").arg(&pid_s).arg("/F");
        c
    };
    #[cfg(not(windows))]
    let _ = sig;
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

/// Poll until `pid` is gone or `wait_secs` elapsed.
pub fn wait_dead(pid: u32, wait_secs: u64) -> bool {
    let deadline = Instant::now() + Duration::from_secs(wait_secs);
    loop {
        if !pid_alive(pid) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// How a VM was stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopResult {
    pub pid: u32,
    pub method: String,
}

/// Stop the VM in `dir`: graceful ACPI powerdown via QMP, then SIGTERM, then SIGKILL.
/// `--force` skips straight to SIGKILL. Returns `Ok(None)` when nothing was running.
pub fn stop_vm(dir: &Path, force: bool, grace_secs: u64) -> Result<Option<StopResult>, CliError> {
    let Some(pid) = running_pid(dir) else {
        let _ = fs::remove_file(qmp_path(dir));
        return Ok(None);
    };
    let finish = |method: &str, dir: &Path| {
        let _ = fs::remove_file(qmp_path(dir));
        remove_pid(dir);
        Ok(Some(StopResult { pid, method: method.to_string() }))
    };
    if force {
        signal(pid, "KILL");
        if !wait_dead(pid, 5) {
            return Err(CliError::failed(format!("could not kill pid {pid}")));
        }
        return finish("SIGKILL (--force)", dir);
    }
    let sock = qmp_path(dir);
    if sock.exists() {
        if let Ok(mut client) = QmpClient::connect(&sock) {
            let _ = client.command(&qmp::system_powerdown_cmd());
        }
    }
    if wait_dead(pid, grace_secs) {
        return finish("QMP system_powerdown", dir);
    }
    signal(pid, "TERM");
    if wait_dead(pid, 5) {
        return finish("SIGTERM", dir);
    }
    signal(pid, "KILL");
    if !wait_dead(pid, 5) {
        return Err(CliError::failed(format!("pid {pid} did not exit after SIGKILL")));
    }
    finish("SIGKILL", dir)
}

/// Capture the VM display to `out` through QMP `screendump` and verify the PNG.
/// Returns the file size in bytes.
pub fn screendump(dir: &Path, out: &Path) -> Result<u64, CliError> {
    if running_pid(dir).is_none() {
        return Err(CliError::failed(format!(
            "VM in {} is not running; start it with `platform-dev ... vm run` first",
            dir.display()
        )));
    }
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| CliError::failed(format!("cannot create {}: {e}", parent.display())))?;
        }
    }
    let abs = if out.is_absolute() {
        out.to_path_buf()
    } else {
        env::current_dir().map_err(|e| CliError::failed(format!("current directory: {e}")))?.join(out)
    };
    let _ = fs::remove_file(&abs);
    let sock = qmp_path(dir);
    let mut client = QmpClient::connect(&sock).map_err(|e| {
        CliError::failed(format!(
            "cannot talk to QMP at {} (is the VM running with QMP?): {}",
            sock.display(),
            e.message
        ))
    })?;
    client.command(&qmp::screendump_cmd(&abs.display().to_string()))?;
    let bytes =
        fs::read(&abs).map_err(|e| CliError::failed(format!("screendump did not create {}: {e}", abs.display())))?;
    if bytes.is_empty() {
        return Err(CliError::failed(format!("screendump wrote an empty file {}", abs.display())));
    }
    if !bytes.starts_with(&PNG_MAGIC) {
        let _ = fs::remove_file(&abs);
        return Err(CliError::failed(format!("screendump {} is not a PNG image", abs.display())));
    }
    Ok(bytes.len() as u64)
}

/// `qemu-img create` argv for a fresh qcow2 disk, or an overlay backed by `base` (untouched).
/// Overlays inherit the backing file's virtual size, so no size is appended for them.
pub fn qemu_img_create_args(disk: &Path, disk_gb: u32, base: Option<&Path>) -> Vec<String> {
    let mut a: Vec<String> = vec!["create".into(), "-f".into(), "qcow2".into()];
    if let Some(b) = base {
        a.extend(["-b".into(), b.display().to_string(), "-F".into(), "qcow2".into()]);
        a.push(disk.display().to_string());
        return a;
    }
    a.push(disk.display().to_string());
    a.push(format!("{disk_gb}G"));
    a
}

/// Parse `--mem` (e.g. `4G`, `4096M`, `4096`) into MiB.
pub fn parse_mem_mb(input: &str) -> Result<u32, CliError> {
    let s = input.trim().to_ascii_lowercase();
    let (num, mult) = if let Some(n) = s.strip_suffix('g') {
        (n, 1024u32)
    } else if let Some(n) = s.strip_suffix('m') {
        (n, 1u32)
    } else {
        (s.as_str(), 1u32)
    };
    let value: u32 = num
        .trim()
        .parse()
        .map_err(|_| CliError::usage(format!("invalid memory size '{input}' (use for example 4G or 4096M)")))?;
    let mb = value.checked_mul(mult).ok_or_else(|| CliError::usage(format!("memory size '{input}' is too large")))?;
    if mb < 128 {
        return Err(CliError::usage(format!("memory size '{input}' is too small (minimum 128M)")));
    }
    Ok(mb)
}

/// Parse `--disk` (e.g. `40G`, `512M`, `40`) into GiB (rounded up for MiB values).
pub fn parse_disk_gb(input: &str) -> Result<u32, CliError> {
    let s = input.trim().to_ascii_lowercase();
    let (num, per_gb) = if let Some(n) = s.strip_suffix('g') {
        (n, 1u32)
    } else if let Some(n) = s.strip_suffix('m') {
        (n, 1024u32)
    } else {
        (s.as_str(), 1u32)
    };
    let value: u32 = num
        .trim()
        .parse()
        .map_err(|_| CliError::usage(format!("invalid disk size '{input}' (use for example 40G or 512M)")))?;
    if value == 0 {
        return Err(CliError::usage(format!("disk size '{input}' must be at least 1G")));
    }
    let gb = if per_gb == 1 { value } else { value.div_ceil(per_gb).max(1) };
    Ok(gb)
}

/// Output of a `qemu-guest-agent` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestResult {
    pub exitcode: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Run `exe` inside the guest via QMP `guest-exec` (needs a running guest agent such as
/// `qemu-guest-agent` on `org.qemu.guest_agent.0`). Fails honestly when no agent answers.
pub fn guest_exec(dir: &Path, exe: &str, args: &[String], timeout_secs: u64) -> Result<GuestResult, CliError> {
    if running_pid(dir).is_none() {
        return Err(CliError::failed(format!("VM in {} is not running", dir.display())));
    }
    let sock = qmp_path(dir);
    let mut client = QmpClient::connect(&sock)
        .map_err(|e| CliError::failed(format!("cannot talk to QMP at {}: {}", sock.display(), e.message)))?;
    let started = client.command(&qmp::guest_exec_cmd(exe, args)).map_err(|e| {
        let msg = e.message;
        let lower = msg.to_ascii_lowercase();
        if lower.contains("guest agent") || lower.contains("devicenotfound") {
            CliError::failed(format!(
                "not available without guest agent (qemu-guest-agent on org.qemu.guest_agent.0): {msg}"
            ))
        } else {
            CliError::failed(format!("guest-exec failed: {msg}"))
        }
    })?;
    let pid = qmp::parse_guest_exec_pid(&started).ok_or_else(|| CliError::failed("guest-exec returned no pid"))?;
    let deadline = Instant::now() + Duration::from_secs(timeout_secs.max(1));
    loop {
        let status: Value = client.command(&qmp::guest_exec_status_cmd(pid))?;
        let parsed = qmp::parse_guest_exec_status(&status);
        if parsed.exited {
            return Ok(GuestResult {
                exitcode: parsed.exitcode.unwrap_or(-1),
                stdout: String::from_utf8_lossy(&parsed.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&parsed.stderr).into_owned(),
            });
        }
        if Instant::now() >= deadline {
            return Err(CliError::failed(format!("guest-exec pid {pid} did not finish within {timeout_secs}s")));
        }
        thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_memory_sizes() {
        assert_eq!(parse_mem_mb("4G").unwrap(), 4096);
        assert_eq!(parse_mem_mb("512M").unwrap(), 512);
        assert_eq!(parse_mem_mb("4096").unwrap(), 4096);
        assert_eq!(parse_mem_mb("2g").unwrap(), 2048);
        assert_eq!(parse_mem_mb("64M").unwrap_err().code, tools::EXIT_USAGE);
        assert_eq!(parse_mem_mb("lots").unwrap_err().code, tools::EXIT_USAGE);
    }

    #[test]
    fn parses_disk_sizes() {
        assert_eq!(parse_disk_gb("40G").unwrap(), 40);
        assert_eq!(parse_disk_gb("40").unwrap(), 40);
        assert_eq!(parse_disk_gb("512M").unwrap(), 1);
        assert_eq!(parse_disk_gb("0G").unwrap_err().code, tools::EXIT_USAGE);
        assert_eq!(parse_disk_gb("").unwrap_err().code, tools::EXIT_USAGE);
    }

    #[test]
    fn metadata_roundtrips_and_lists() {
        let root = std::env::temp_dir().join(format!("platform-dev-vm-unit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("demo");
        let disk = dir.join("demo.qcow2");
        let mut meta = VmMeta::new("demo", "windows", &dir, &disk, 4096, 4, 40);
        meta.display = "vnc".to_string();
        meta.vnc_port = 5903;
        meta.base = Some("/base.qcow2".to_string());
        save_meta(&dir, &meta).unwrap();
        let loaded = load_meta(&dir, "demo").unwrap();
        assert_eq!(loaded, meta);
        assert!(meta_path(&dir, "demo").is_file());
        let listed = list_metas(&root);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "demo");
        // A second VM name sorts after the first; unrelated json files are ignored.
        fs::write(dir.join("other.json"), b"{}").unwrap();
        let mut meta2 =
            VmMeta::new("alpha", "windows", &root.join("alpha"), &root.join("alpha/alpha.qcow2"), 2048, 2, 20);
        meta2.created_unix = meta.created_unix;
        save_meta(&root.join("alpha"), &meta2).unwrap();
        let listed = list_metas(&root);
        assert_eq!(listed.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["alpha", "demo"]);
        assert!(load_meta(&dir, "missing").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn pidfile_logic_detects_stale_and_live_pids() {
        let dir = std::env::temp_dir().join(format!("platform-dev-vm-pid-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(running_pid(&dir), None);
        write_pid(&dir, std::process::id()).unwrap();
        assert_eq!(read_pid(&dir), Some(std::process::id()));
        assert_eq!(running_pid(&dir), Some(std::process::id()));
        assert!(pid_alive(std::process::id()));
        // Stale pidfile is dropped.
        write_pid(&dir, 999_999_999).unwrap();
        assert!(!pid_alive(999_999_999));
        assert_eq!(running_pid(&dir), None);
        assert!(!pid_path(&dir).exists());
        remove_pid(&dir);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn detached_spawn_and_force_stop() {
        let Some(sleep) = tools::which("sleep") else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("platform-dev-vm-spawn-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let pid = spawn_detached(&sleep, &["30".to_string()], &log_path(&dir), &dir).unwrap();
        assert!(pid_alive(pid));
        assert_eq!(running_pid(&dir), Some(pid));
        let stopped = stop_vm(&dir, true, 1).unwrap().unwrap();
        assert_eq!(stopped.pid, pid);
        assert!(stopped.method.contains("SIGKILL"));
        assert_eq!(running_pid(&dir), None);
        assert!(stop_vm(&dir, false, 1).unwrap().is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
