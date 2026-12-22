//! Windows: check and set up the `x86_64-pc-windows-gnu` Rust cross toolchain (rustup target +
//! mingw linker), cross-compile with cargo, and run `.exe` binaries under Wine.
//!
//! Windows VMs (QEMU/virt-manager) are handled by the Linux VM helper; MSIX packaging and
//! PowerShell notes live in the bundled Windows skill.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tools::{self, CliError};
use crate::vm::{self, VmMeta};

/// Rust target triple used by `windows setup-gnu` and `windows cross`.
pub const GNU_TARGET: &str = "x86_64-pc-windows-gnu";

/// Inventory of Windows cross/runtime tooling on this host.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowsInfo {
    pub host: String,
    pub rustup: Option<String>,
    pub rust_target: String,
    pub rust_target_installed: bool,
    pub mingw_gcc: Option<String>,
    pub mingw_ld: Option<String>,
    pub wine: Option<String>,
    pub qemu: Option<String>,
    pub ready: bool,
    pub notes: Vec<String>,
}

/// Parse `rustup target list --installed` output into target triples.
pub fn parse_installed_targets(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// Probe rustup, mingw, Wine and QEMU (`doctor` and `windows setup-gnu`).
pub fn probe() -> WindowsInfo {
    let rustup = tools::which("rustup");
    let installed_list = rustup.as_ref().and_then(|r| tools::run_text(r, &["target", "list", "--installed"]));
    let rust_target_installed =
        installed_list.as_deref().map(|s| parse_installed_targets(s).iter().any(|t| t == GNU_TARGET)).unwrap_or(false);
    let mingw_gcc = tools::which("x86_64-w64-mingw32-gcc");
    let mingw_ld = tools::which("x86_64-w64-mingw32-ld");
    let wine = tools::which("wine").or_else(|| tools::which("wine64"));
    let qemu = tools::which("qemu-system-x86_64");
    let mut notes: Vec<String> = Vec::new();
    if rustup.is_none() {
        notes.push(
            "rustup not found: install Rust from https://rustup.rs, then `rustup target add x86_64-pc-windows-gnu`"
                .to_string(),
        );
    } else if !rust_target_installed {
        notes.push("rustup target add x86_64-pc-windows-gnu".to_string());
    }
    if mingw_gcc.is_none() {
        match &mingw_ld {
            Some(ld) => notes.push(format!(
                "only {} found: cargo's GNU linker is x86_64-w64-mingw32-gcc; install it (sudo apt install gcc-mingw-w64-x86-64, or brew install mingw-w64)",
                tools::display_path(ld)
            )),
            None => notes.push(
                "mingw linker not found: install gcc-mingw-w64-x86-64 (Debian/Ubuntu) or mingw-w64 (macOS)".to_string(),
            ),
        }
    }
    if wine.is_none() {
        notes.push(
            "Wine not found: running a .exe on this host needs Wine (sudo apt install wine64); the .exe can still run in a Windows VM (platform-dev linux vm)".to_string(),
        );
    }
    if qemu.is_none() {
        notes.push("QEMU not found for Windows VMs: sudo apt install qemu-system-x86".to_string());
    }
    let ready = rust_target_installed && mingw_gcc.is_some();
    WindowsInfo {
        host: format!("{} {}", tools::host_os(), tools::host_arch()),
        rustup: rustup.map(|p| tools::display_path(&p)),
        rust_target: GNU_TARGET.to_string(),
        rust_target_installed,
        mingw_gcc: mingw_gcc.map(|p| tools::display_path(&p)),
        mingw_ld: mingw_ld.map(|p| tools::display_path(&p)),
        wine: wine.map(|p| tools::display_path(&p)),
        qemu: qemu.map(|p| tools::display_path(&p)),
        ready,
        notes,
    }
}

fn print_info(info: &WindowsInfo) {
    println!("host: {}", info.host);
    match &info.rustup {
        Some(p) => println!("rustup: {p}"),
        None => println!("rustup: missing"),
    }
    println!("target {}: {}", info.rust_target, if info.rust_target_installed { "installed" } else { "missing" });
    for (label, value) in [
        ("mingw gcc", &info.mingw_gcc),
        ("mingw ld", &info.mingw_ld),
        ("wine", &info.wine),
        ("qemu-system-x86_64", &info.qemu),
    ] {
        match value {
            Some(v) => println!("{label}: {v}"),
            None => println!("{label}: missing"),
        }
    }
    println!("build: cargo build --target {} --release", info.rust_target);
    println!("run:   wine target/{}/release/<app>.exe", info.rust_target);
    for note in &info.notes {
        println!("note: {note}");
    }
    println!("status: {}", if info.ready { "ready" } else { "not ready" });
}

/// `platform-dev windows setup-gnu [--install] [--dry-run]`
pub fn cmd_setup_gnu(install: bool, dry_run: bool, json: bool) -> Result<(), CliError> {
    let mut info = probe();
    if install && !info.rust_target_installed {
        let rustup = tools::which("rustup")
            .ok_or_else(|| CliError::failed("rustup not found: install Rust from https://rustup.rs first"))?;
        let args = ["target", "add", GNU_TARGET];
        if dry_run {
            println!("rustup target add {GNU_TARGET}");
        } else {
            let out = tools::run_capture(&rustup, &args)?;
            if !out.status.success() {
                return Err(CliError::failed(format!(
                    "rustup target add {GNU_TARGET} failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )));
            }
            info = probe();
            if !info.rust_target_installed {
                return Err(CliError::failed(format!(
                    "rustup target add ran but {GNU_TARGET} is still not listed by `rustup target list --installed`"
                )));
            }
        }
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&info).unwrap_or_default());
    } else {
        print_info(&info);
    }
    if info.ready {
        Ok(())
    } else {
        Err(CliError::failed("Windows GNU cross toolchain not ready — fix the notes above"))
    }
}

/// Cargo argv for a GNU Windows cross build.
pub fn cross_args(release: bool) -> Vec<String> {
    let mut args = vec!["build".to_string(), "--target".to_string(), GNU_TARGET.to_string()];
    if release {
        args.push("--release".to_string());
    }
    args
}

/// `platform-dev windows cross [--dir DIR] [--release] [--dry-run]`
pub fn cmd_cross(dir: Option<&Path>, release: bool, dry_run: bool) -> Result<(), CliError> {
    let dir = match dir {
        Some(d) => d.to_path_buf(),
        None => env::current_dir().map_err(|e| CliError::failed(format!("current directory: {e}")))?,
    };
    if !dir.is_dir() {
        return Err(CliError::failed(format!("project directory not found: {}", dir.display())));
    }
    let args = cross_args(release);
    let line = format!("cargo {}", args.join(" "));
    if dry_run {
        println!("{line}   # in {}", dir.display());
        return Ok(());
    }
    let cargo = env::var_os("CARGO")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| tools::which("cargo"))
        .ok_or_else(|| CliError::failed("cargo not found: install Rust (https://rustup.rs)"))?;
    let status = tools::run_inherit_in(&dir, &cargo, &args)?;
    if !status.success() {
        return Err(CliError::failed(format!("cargo build failed ({status}); run `platform-dev windows setup-gnu`")));
    }
    let profile = if release { "release" } else { "debug" };
    println!("built: {}/target/{GNU_TARGET}/{profile}", dir.display());
    Ok(())
}

/// `platform-dev windows run-wine <exe> [-- args...]`
pub fn cmd_run_wine(exe: &Path, args: &[String], dry_run: bool) -> Result<(), CliError> {
    if !exe.is_file() {
        return Err(CliError::failed(format!("exe not found: {}", exe.display())));
    }
    let wine = tools::which("wine")
        .or_else(|| tools::which("wine64"))
        .ok_or_else(|| CliError::failed("wine not found: install Wine (sudo apt install wine64) or run the .exe in a Windows VM (platform-dev linux vm)"))?;
    let mut argv = vec![exe.display().to_string()];
    argv.extend(args.iter().cloned());
    if dry_run {
        println!("{}", tools::format_command(&wine, &argv));
        return Ok(());
    }
    let status = tools::run_inherit(&wine, &argv)?;
    if !status.success() {
        let code = status.code().and_then(|c| u8::try_from(c).ok()).filter(|c| *c != 0).unwrap_or(tools::EXIT_FAIL);
        return Err(CliError::new(code, format!("wine exited with {status}")));
    }
    Ok(())
}

/// The artifact path a cross build produces.
pub fn artifact_path(project: &Path, exe_name: &str, release: bool) -> PathBuf {
    let profile = if release { "release" } else { "debug" };
    project.join("target").join(GNU_TARGET).join(profile).join(exe_name)
}

// ---------------------------------------------------------------------------------------------
// QEMU/KVM Windows VM lifecycle: `platform-dev windows vm ...`
// ---------------------------------------------------------------------------------------------

/// Root directory for Windows VMs: `$PLATFORM_DEV_WINDOWS_VM_DIR` or `~/vms`.
pub fn vm_root() -> PathBuf {
    if let Some(v) = env::var_os("PLATFORM_DEV_WINDOWS_VM_DIR") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    tools::home_dir().join("vms")
}

/// Resolve a VM directory: explicit `--dir`, else `<root>/<name>`.
fn resolve_vm_dir(name: &str, dir: Option<&Path>) -> PathBuf {
    match dir {
        Some(d) => d.to_path_buf(),
        None => vm_root().join(name),
    }
}

/// Options for `windows vm create`.
#[derive(Debug, Clone)]
pub struct VmCreateOpts {
    pub name: String,
    pub iso: Option<PathBuf>,
    pub qcow2: Option<PathBuf>,
    pub mem: String,
    pub cpus: u32,
    pub disk: String,
    pub display: String,
    pub vnc_port: u16,
    pub disk_bus: String,
    pub dir: Option<PathBuf>,
    pub dry_run: bool,
}

/// `qemu-img create` argv: a fresh disk, or an overlay backed by an existing qcow2 (base untouched).
pub fn create_disk_args(disk: &Path, disk_gb: u32, base: Option<&Path>) -> Vec<String> {
    vm::qemu_img_create_args(disk, disk_gb, base)
}

/// `platform-dev windows vm create`
pub fn cmd_vm_create(opts: &VmCreateOpts) -> Result<(), CliError> {
    if !tools::safe_name(&opts.name) {
        return Err(CliError::usage(format!(
            "invalid VM name '{}': use letters, digits, '.', '_' or '-' (no leading dot or dash)",
            opts.name
        )));
    }
    if opts.cpus == 0 {
        return Err(CliError::usage("--cpus must be at least 1"));
    }
    if !matches!(opts.display.as_str(), "vnc" | "gtk" | "none") {
        return Err(CliError::usage(format!("invalid --display '{}' (vnc | gtk | none)", opts.display)));
    }
    if !matches!(opts.disk_bus.as_str(), "virtio" | "ide") {
        return Err(CliError::usage(format!("invalid --disk-bus '{}' (virtio | ide)", opts.disk_bus)));
    }
    if !(5900..=5999).contains(&opts.vnc_port) {
        return Err(CliError::usage(format!(
            "invalid --vnc-port {}: use 5900..5999 (5901 = VNC display :1)",
            opts.vnc_port
        )));
    }
    let mem_mb = vm::parse_mem_mb(&opts.mem)?;
    let disk_gb = vm::parse_disk_gb(&opts.disk)?;
    let base: Option<PathBuf> = match (&opts.iso, &opts.qcow2) {
        (Some(_), Some(_)) => {
            return Err(CliError::usage("use either --iso or --qcow2, not both"));
        }
        (None, None) => {
            return Err(CliError::usage("provide --iso PATH (installer) or --qcow2 PATH (existing disk to overlay)"));
        }
        (Some(iso), None) => {
            if !iso.is_file() {
                return Err(CliError::failed(format!("installer ISO not found: {}", iso.display())));
            }
            None
        }
        (None, Some(base)) => {
            if !base.is_file() {
                return Err(CliError::failed(format!("base qcow2 not found: {}", base.display())));
            }
            Some(fs::canonicalize(base).map_err(|e| CliError::failed(format!("resolve {}: {e}", base.display())))?)
        }
    };
    let dir = resolve_vm_dir(&opts.name, opts.dir.as_deref());
    let disk = dir.join(format!("{}.qcow2", opts.name));
    let meta_file = vm::meta_path(&dir, &opts.name);
    if meta_file.exists() || disk.exists() {
        return Err(CliError::failed(format!(
            "refusing to overwrite existing VM '{}' in {}; pick another --name or remove the old files",
            opts.name,
            dir.display()
        )));
    }
    let qemu_img = tools::which("qemu-img")
        .ok_or_else(|| CliError::failed("qemu-img not found: install qemu-utils (sudo apt install qemu-utils)"))?;
    let args = create_disk_args(&disk, disk_gb, base.as_deref());
    if opts.dry_run {
        println!("{}", tools::format_command(&qemu_img, &args));
        println!("# would write metadata {}", meta_file.display());
        return Ok(());
    }
    fs::create_dir_all(&dir).map_err(|e| CliError::failed(format!("create {}: {e}", dir.display())))?;
    let out = tools::run_capture(&qemu_img, &tools::as_strs(&args))?;
    if !out.status.success() {
        return Err(CliError::failed(format!(
            "qemu-img create failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    if !disk.is_file() {
        return Err(CliError::failed(format!("qemu-img reported success but {} is missing", disk.display())));
    }
    let mut meta = VmMeta::new(&opts.name, "windows", &dir, &disk, mem_mb, opts.cpus, disk_gb);
    meta.display = opts.display.clone();
    meta.vnc_port = opts.vnc_port;
    meta.disk_bus = opts.disk_bus.clone();
    meta.base = base.map(|p| p.display().to_string());
    meta.iso = opts.iso.as_ref().map(|p| p.display().to_string());
    vm::save_meta(&dir, &meta)?;
    println!("created VM '{}' in {}", opts.name, dir.display());
    println!("  disk:    {} ({} GiB)", disk.display(), disk_gb);
    if let Some(base) = &meta.base {
        println!("  overlay: backed by {base} (base stays untouched)");
    }
    if let Some(iso) = &meta.iso {
        println!("  iso:     {iso}");
    }
    println!("  meta:    {}", meta_file.display());
    println!(
        "  config:  {} MiB RAM, {} vCPU, display {}, VNC port {}",
        meta.mem_mb, meta.cpus, meta.display, meta.vnc_port
    );
    println!("next: platform-dev windows vm run --name {}", opts.name);
    Ok(())
}

/// Build the full `qemu-system-x86_64` argv for a Windows VM. Pure so tests lock down the layout.
pub fn build_vm_args(
    meta: &VmMeta,
    kvm: bool,
    display: &str,
    rdp_port: Option<u16>,
    guest_agent: bool,
    qmp_sock: &Path,
) -> Vec<String> {
    let mut a: Vec<String> = vec!["-name".into(), meta.name.clone(), "-machine".into(), "q35".into()];
    if kvm {
        a.extend(["-accel".into(), "kvm".into(), "-cpu".into(), "host".into()]);
    } else {
        a.extend(["-accel".into(), "tcg".into(), "-cpu".into(), "qemu64".into()]);
    }
    a.extend(["-smp".into(), meta.cpus.to_string(), "-m".into(), meta.mem_mb.to_string()]);
    a.extend(["-drive".into(), format!("file={},if=none,id=disk0,format=qcow2", meta.disk), "-device".into()]);
    if meta.disk_bus == "ide" {
        a.push("ide-hd,drive=disk0,bus=ide.0".into());
    } else {
        a.push("virtio-blk-pci,drive=disk0".into());
    }
    if let Some(iso) = &meta.iso {
        a.extend(["-drive".into(), format!("file={iso},media=cdrom,readonly=on")]);
    }
    let mut netdev = String::from("user,id=net0");
    if let Some(port) = rdp_port {
        netdev.push_str(&format!(",hostfwd=tcp:127.0.0.1:{port}-:3389"));
    }
    a.extend(["-netdev".into(), netdev, "-device".into(), "e1000e,netdev=net0".into()]);
    a.extend([
        "-device".into(),
        "qemu-xhci".into(),
        "-device".into(),
        "usb-tablet".into(),
        "-audiodev".into(),
        "none,id=snd0".into(),
        "-device".into(),
        "intel-hda".into(),
        "-device".into(),
        "hda-duplex,audiodev=snd0".into(),
    ]);
    if let Some(share) = &meta.share_dir {
        a.extend(["-virtfs".into(), format!("local,path={share},mount_tag=share,security_model=none")]);
    }
    if guest_agent {
        let qga = vm::qga_path(Path::new(&meta.dir));
        a.extend([
            "-device".into(),
            "virtio-serial-pci".into(),
            "-chardev".into(),
            format!("socket,path={},server=on,wait=off,id=qga0", qga.display()),
            "-device".into(),
            "virtserialport,chardev=qga0,name=org.qemu.guest_agent.0".into(),
        ]);
    }
    match display {
        "vnc" => {
            a.extend([
                "-display".into(),
                "none".into(),
                "-vnc".into(),
                format!("127.0.0.1:{}", meta.vnc_port.saturating_sub(5900)),
            ]);
        }
        "gtk" => a.extend(["-display".into(), "gtk".into()]),
        _ => a.extend(["-display".into(), "none".into()]),
    }
    a.extend(["-qmp".into(), format!("unix:{},server=on,wait=off", qmp_sock.display())]);
    a
}

/// Options for `windows vm run`.
#[derive(Debug, Clone)]
pub struct VmRunOpts {
    pub name: String,
    pub headless: bool,
    pub port: Option<u16>,
    pub guest_agent: bool,
    pub dir: Option<PathBuf>,
    pub dry_run: bool,
}

/// `platform-dev windows vm run`
pub fn cmd_vm_run(opts: &VmRunOpts) -> Result<(), CliError> {
    if !tools::safe_name(&opts.name) {
        return Err(CliError::usage(format!("invalid VM name '{}'", opts.name)));
    }
    let dir = resolve_vm_dir(&opts.name, opts.dir.as_deref());
    let mut meta = vm::load_meta(&dir, &opts.name).map_err(|e| {
        CliError::failed(format!(
            "{} — create it first: platform-dev windows vm create --name {} --iso <iso>|--qcow2 <base.qcow2>",
            e.message, opts.name
        ))
    })?;
    if !Path::new(&meta.disk).is_file() {
        return Err(CliError::failed(format!("VM disk missing: {}", meta.disk)));
    }
    if let Some(pid) = vm::running_pid(&dir) {
        return Err(CliError::failed(format!(
            "VM '{}' is already running (pid {pid}); stop it first: platform-dev windows vm stop --name {}",
            opts.name, opts.name
        )));
    }
    let qemu = tools::which("qemu-system-x86_64").ok_or_else(|| {
        CliError::failed("qemu-system-x86_64 not found: install qemu-system-x86 (sudo apt install qemu-system-x86)")
    })?;
    let kvm = tools::kvm_available();
    let display = if opts.headless { "vnc".to_string() } else { meta.display.clone() };
    let rdp_port = opts.port.or(meta.rdp_port);
    let guest_agent = meta.guest_agent || opts.guest_agent;
    let qmp = vm::qmp_path(&dir);
    let args = build_vm_args(&meta, kvm, &display, rdp_port, guest_agent, &qmp);
    if opts.dry_run {
        println!("{}", tools::format_command(&qemu, &args));
        if display == "vnc" {
            println!("# VNC: 127.0.0.1:{} (display :{})", meta.vnc_port, meta.vnc_port.saturating_sub(5900));
        }
        if !kvm {
            println!("# note: KVM unavailable (/dev/kvm); argv falls back to TCG (very slow for Windows)");
        }
        return Ok(());
    }
    if !kvm {
        eprintln!("note: KVM unavailable (/dev/kvm missing or not writable); running Windows under TCG (very slow)");
    }
    let _ = fs::remove_file(&qmp);
    let _ = fs::remove_file(vm::qga_path(&dir));
    let log = vm::log_path(&dir);
    let pid = vm::spawn_detached(&qemu, &args, &log, &dir)?;
    meta.rdp_port = rdp_port;
    meta.guest_agent = guest_agent;
    vm::save_meta(&dir, &meta)?;
    println!("started VM '{}' (pid {pid})", opts.name);
    println!("  qmp:   {}", qmp.display());
    println!("  log:   {}", log.display());
    if display == "vnc" {
        println!("  vnc:   127.0.0.1:{} (display :{})", meta.vnc_port, meta.vnc_port.saturating_sub(5900));
    } else {
        println!("  display: {display}");
    }
    if let Some(port) = rdp_port {
        println!("  rdp:   hostfwd tcp:127.0.0.1:{port} -> guest :3389");
    }
    if let Some(share) = &meta.share_dir {
        println!("  share: {share} (virtfs mount_tag=share; see `platform-dev windows vm share --help`)");
    }
    if guest_agent {
        println!("  guest agent channel: {}", vm::qga_path(&dir).display());
    }
    println!("  stop:  platform-dev windows vm stop --name {}", opts.name);
    Ok(())
}

fn state_json(meta: &VmMeta, running: bool, pid: Option<u32>) -> serde_json::Value {
    let mut v = serde_json::to_value(meta).unwrap_or(serde_json::Value::Null);
    if let Some(obj) = v.as_object_mut() {
        obj.insert("running".to_string(), serde_json::json!(running));
        obj.insert("pid".to_string(), serde_json::json!(pid));
    }
    v
}

/// `platform-dev windows vm list`
pub fn cmd_vm_list(json: bool) -> Result<(), CliError> {
    let root = vm_root();
    let metas = vm::list_metas(&root);
    let rows: Vec<(VmMeta, Option<u32>)> = metas
        .into_iter()
        .map(|m| {
            let pid = vm::running_pid(Path::new(&m.dir));
            (m, pid)
        })
        .collect();
    if json {
        let vms: Vec<serde_json::Value> = rows.iter().map(|(m, pid)| state_json(m, pid.is_some(), *pid)).collect();
        let v = serde_json::json!({"root": tools::display_path(&root), "kvm": tools::kvm_available(), "vms": vms});
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return Ok(());
    }
    println!("vm dir: {}", tools::display_path(&root));
    if rows.is_empty() {
        println!("Windows VMs: none (create one: platform-dev windows vm create --name win11 --iso <iso>|--qcow2 <base.qcow2>)");
        return Ok(());
    }
    println!(
        "{:<16} {:<8} {:<8} {:<7} {:<6} {:>6} {:>4}  DISK",
        "NAME", "STATE", "PID", "DISPLAY", "VNC", "RAM", "CPU"
    );
    for (m, pid) in &rows {
        println!(
            "{:<16} {:<8} {:<8} {:<7} {:<6} {:>4}G {:>4}  {}",
            m.name,
            if pid.is_some() { "running" } else { "stopped" },
            pid.map(|p| p.to_string()).unwrap_or_else(|| "-".to_string()),
            m.display,
            m.vnc_port,
            m.mem_mb / 1024,
            m.cpus,
            m.disk
        );
    }
    Ok(())
}

/// `platform-dev windows vm stop --name N [--force]`
pub fn cmd_vm_stop(name: &str, force: bool, dir: Option<&Path>) -> Result<(), CliError> {
    if !tools::safe_name(name) {
        return Err(CliError::usage(format!("invalid VM name '{name}'")));
    }
    let dir = resolve_vm_dir(name, dir);
    let _meta = vm::load_meta(&dir, name)?;
    match vm::stop_vm(&dir, force, 20)? {
        Some(res) => println!("stopped VM '{name}' (pid {}) via {}", res.pid, res.method),
        None => println!("VM '{name}' is not running"),
    }
    Ok(())
}

/// `platform-dev windows vm screenshot --name N --out FILE`
pub fn cmd_vm_screenshot(name: &str, out: &Path, dir: Option<&Path>) -> Result<(), CliError> {
    if !tools::safe_name(name) {
        return Err(CliError::usage(format!("invalid VM name '{name}'")));
    }
    let dir = resolve_vm_dir(name, dir);
    let _meta = vm::load_meta(&dir, name)?;
    let bytes = vm::screendump(&dir, out)?;
    println!("saved {} ({bytes} bytes) from VM '{name}' via QMP screendump", out.display());
    Ok(())
}

/// `platform-dev windows vm share --name N --dir DIR`
pub fn cmd_vm_share(name: &str, share_dir: &Path, vm_dir: Option<&Path>) -> Result<(), CliError> {
    if !tools::safe_name(name) {
        return Err(CliError::usage(format!("invalid VM name '{name}'")));
    }
    if !share_dir.is_dir() {
        return Err(CliError::failed(format!("share directory not found: {}", share_dir.display())));
    }
    let dir = resolve_vm_dir(name, vm_dir);
    let mut meta = vm::load_meta(&dir, name)?;
    let abs =
        fs::canonicalize(share_dir).map_err(|e| CliError::failed(format!("resolve {}: {e}", share_dir.display())))?;
    meta.share_dir = Some(abs.display().to_string());
    vm::save_meta(&dir, &meta)?;
    println!("share configured for VM '{name}': {}", abs.display());
    println!("qemu arg: -virtfs local,path={},mount_tag=share,security_model=none", abs.display());
    if let Some(pid) = vm::running_pid(&dir) {
        println!("note: VM is running (pid {pid}); restart it to attach the share (stop, then run)");
    } else {
        println!("note: the share is attached on the next `windows vm run --name {name}`");
    }
    println!("Windows side: 9p has no inbox client, so mount it one of these ways:");
    println!("  1) QEMU SMB: run with `-netdev user,id=net0,smb=<dir>` (host needs samba/smbd) and open the QEMU SMB share \\\\10.0.2.4\\qemu in Explorer");
    println!("  2) WinFsp + a VirtIO-FS driver, or copy files onto a FAT/ISO virtual disk attached to the VM");
    Ok(())
}

fn resolve_vm_dir_checked(name: &str, dir: Option<&Path>) -> Result<(PathBuf, VmMeta), CliError> {
    if !tools::safe_name(name) {
        return Err(CliError::usage(format!("invalid VM name '{name}'")));
    }
    let dir = resolve_vm_dir(name, dir);
    let meta = vm::load_meta(&dir, name)?;
    Ok((dir, meta))
}

/// `platform-dev windows vm exec --name N --exe PATH [-- args...]`
pub fn cmd_vm_exec(name: &str, exe: &str, args: &[String], timeout: u64, dir: Option<&Path>) -> Result<(), CliError> {
    let (dir, meta) = resolve_vm_dir_checked(name, dir)?;
    if !meta.guest_agent {
        return Err(CliError::failed(
            "not available without guest agent: start the VM with `windows vm run --name N --guest-agent` and install qemu-guest-agent inside Windows (channel org.qemu.guest_agent.0)",
        ));
    }
    let res = vm::guest_exec(&dir, exe, args, timeout)?;
    if !res.stdout.is_empty() {
        print!("{}", res.stdout);
        if !res.stdout.ends_with('\n') {
            println!();
        }
    }
    if !res.stderr.is_empty() {
        eprint!("{}", res.stderr);
        if !res.stderr.ends_with('\n') {
            eprintln!();
        }
    }
    if res.exitcode != 0 {
        return Err(CliError::failed(format!("guest command exited with code {}", res.exitcode)));
    }
    println!("guest command exited 0");
    Ok(())
}

/// `platform-dev windows vm smoke-test --name N --exe PATH [-- args...]`
pub fn cmd_vm_smoke_test(
    name: &str,
    exe: &str,
    args: &[String],
    timeout: u64,
    dir: Option<&Path>,
) -> Result<(), CliError> {
    let (dir_res, meta) = resolve_vm_dir_checked(name, dir)?;
    if !meta.guest_agent {
        return Err(CliError::failed(
            "not available without guest agent: start the VM with `windows vm run --name N --guest-agent` and install qemu-guest-agent inside Windows (channel org.qemu.guest_agent.0)",
        ));
    }
    let res = vm::guest_exec(&dir_res, exe, args, timeout)?;
    if !res.stdout.is_empty() {
        println!("stdout:\n{}", res.stdout.trim_end());
    }
    if !res.stderr.is_empty() {
        println!("stderr:\n{}", res.stderr.trim_end());
    }
    if res.exitcode != 0 {
        return Err(CliError::failed(format!("smoke-test FAILED: {exe} exited with code {}", res.exitcode)));
    }
    println!("smoke-test PASS: {exe} exited 0");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_installed_targets() {
        let list =
            parse_installed_targets("aarch64-linux-android\nx86_64-pc-windows-gnu\n\nx86_64-unknown-linux-gnu\n");
        assert!(list.contains(&GNU_TARGET.to_string()));
        assert_eq!(list.len(), 3);
    }

    #[test]
    fn cross_args_release() {
        assert_eq!(cross_args(false), vec!["build", "--target", "x86_64-pc-windows-gnu"]);
        assert_eq!(cross_args(true), vec!["build", "--target", "x86_64-pc-windows-gnu", "--release"]);
    }

    #[test]
    fn artifact_path_layout() {
        let p = artifact_path(Path::new("/proj"), "app.exe", true);
        assert_eq!(p, Path::new("/proj/target/x86_64-pc-windows-gnu/release/app.exe"));
        assert!(std::fs::metadata(p).is_err());
    }

    #[test]
    fn vm_create_disk_args_fresh_and_overlay() {
        let fresh = create_disk_args(Path::new("/vms/win/win.qcow2"), 40, None);
        assert_eq!(fresh, vec!["create", "-f", "qcow2", "/vms/win/win.qcow2", "40G"]);
        let overlay = create_disk_args(Path::new("/vms/win/win.qcow2"), 40, Some(Path::new("/base/win11.qcow2")));
        assert_eq!(
            overlay,
            vec!["create", "-f", "qcow2", "-b", "/base/win11.qcow2", "-F", "qcow2", "/vms/win/win.qcow2"]
        );
    }

    #[test]
    fn vm_argv_has_q35_kvm_virtio_net_usb_audio_qmp() {
        let mut meta =
            VmMeta::new("win11", "windows", Path::new("/vms/win11"), Path::new("/vms/win11/win11.qcow2"), 4096, 4, 40);
        meta.display = "vnc".into();
        meta.vnc_port = 5903;
        meta.share_dir = Some("/tmp/share".into());
        meta.iso = Some("/isos/Win11.iso".into());
        let args = build_vm_args(&meta, true, "vnc", Some(13389), true, Path::new("/vms/win11/qmp.sock"));
        // Normalize separators so joined paths render the same on Windows (no-op on unix).
        let joined = args.join(" ").replace('\\', "/");
        for want in [
            "-name win11",
            "-machine q35",
            "-accel kvm -cpu host",
            "-smp 4 -m 4096",
            "-drive file=/vms/win11/win11.qcow2,if=none,id=disk0,format=qcow2",
            "-device virtio-blk-pci,drive=disk0",
            "-drive file=/isos/Win11.iso,media=cdrom,readonly=on",
            "-netdev user,id=net0,hostfwd=tcp:127.0.0.1:13389-:3389",
            "-device e1000e,netdev=net0",
            "-device qemu-xhci",
            "-device usb-tablet",
            "-audiodev none,id=snd0",
            "-device intel-hda",
            "-device hda-duplex,audiodev=snd0",
            "-virtfs local,path=/tmp/share,mount_tag=share,security_model=none",
            "-chardev socket,path=/vms/win11/qga.sock,server=on,wait=off,id=qga0",
            "name=org.qemu.guest_agent.0",
            "-display none -vnc 127.0.0.1:3",
            "-qmp unix:/vms/win11/qmp.sock,server=on,wait=off",
        ] {
            assert!(joined.contains(want), "missing `{want}` in:\n{joined}");
        }
        assert!(!joined.contains("virtio-serial-pci,drive"));
    }

    #[test]
    fn vm_argv_tcg_ide_gtk_branches() {
        let mut meta = VmMeta::new("w", "windows", Path::new("/v/w"), Path::new("/v/w/w.qcow2"), 2048, 2, 20);
        meta.disk_bus = "ide".into();
        meta.display = "gtk".into();
        let args = build_vm_args(&meta, false, "gtk", None, false, Path::new("/v/w/qmp.sock"));
        let joined = args.join(" ");
        assert!(joined.contains("-accel tcg -cpu qemu64"));
        assert!(joined.contains("-device ide-hd,drive=disk0,bus=ide.0"));
        assert!(joined.contains("-display gtk"));
        assert!(!joined.contains("-vnc"));
        assert!(!joined.contains("hostfwd"));
        assert!(!joined.contains("-virtfs"));
        assert!(!joined.contains("org.qemu.guest_agent.0"));
    }
}
