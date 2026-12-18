//! Linux: QEMU/KVM VM helper (`qemu-img create`, `qemu-system-x86_64` with `-enable-kvm` when
//! `/dev/kvm` is usable), Docker distro sandboxes (`linux container run|list|stop`), libvirt
//! domain listing and the build/packaging tool inventory (flatpak, appimagetool, systemctl).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tools::{self, CliError};

/// Directory holding qcow2 disks: `$PLATFORM_DEV_VM_DIR` or `~/.local/share/platform-dev/vms`.
pub fn vm_dir() -> PathBuf {
    if let Some(v) = env::var_os("PLATFORM_DEV_VM_DIR") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    tools::home_dir().join(".local/share/platform-dev/vms")
}

/// Inventory of Linux VM/build/packaging tools.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinuxInfo {
    pub host: String,
    pub qemu_system: Option<String>,
    pub qemu_img: Option<String>,
    pub virsh: Option<String>,
    pub docker: Option<String>,
    pub docker_server: Option<String>,
    pub flatpak: Option<String>,
    pub appimagetool: Option<String>,
    pub systemctl: Option<String>,
    pub kvm: bool,
    pub notes: Vec<String>,
}

/// Probe Linux tools.
pub fn probe() -> LinuxInfo {
    let qemu_system = tools::which("qemu-system-x86_64");
    let qemu_img = tools::which("qemu-img");
    let virsh = tools::which("virsh");
    let docker = tools::which("docker");
    let docker_server = docker
        .as_ref()
        .and_then(|d| tools::run_text(d, &["info", "--format", "{{.ServerVersion}}"]))
        .filter(|s| !s.is_empty());
    let flatpak = tools::which("flatpak");
    let appimagetool = tools::which("appimagetool");
    let systemctl = tools::which("systemctl");
    let kvm = tools::kvm_available();
    let mut notes = Vec::new();
    if !kvm {
        notes.push("KVM unavailable (/dev/kvm missing or not writable): add your user to the kvm group or enable VT-x/AMD-V in firmware; VMs will run without acceleration".to_string());
    }
    if qemu_img.is_none() {
        notes.push("qemu-img not found: sudo apt install qemu-utils".to_string());
    }
    if qemu_system.is_none() {
        notes.push("qemu-system-x86_64 not found: sudo apt install qemu-system-x86".to_string());
    }
    if docker.is_none() {
        notes.push("docker not found: install Docker Engine to run linux container sandboxes".to_string());
    } else if docker_server.is_none() {
        notes.push(
            "docker CLI found but the daemon is not reachable: start Docker or add your user to the docker group"
                .to_string(),
        );
    }
    if appimagetool.is_none() {
        notes.push(
            "appimagetool not found: download the AppImageKit appimagetool release or use flatpak-builder".to_string(),
        );
    }
    LinuxInfo {
        host: format!("{} {}", tools::host_os(), tools::host_arch()),
        qemu_system: qemu_system.map(|p| tools::display_path(&p)),
        qemu_img: qemu_img.map(|p| tools::display_path(&p)),
        virsh: virsh.map(|p| tools::display_path(&p)),
        docker: docker.map(|p| tools::display_path(&p)),
        docker_server,
        flatpak: flatpak.map(|p| tools::display_path(&p)),
        appimagetool: appimagetool.map(|p| tools::display_path(&p)),
        systemctl: systemctl.map(|p| tools::display_path(&p)),
        kvm,
        notes,
    }
}

fn print_tools(info: &LinuxInfo) {
    println!("host: {}", info.host);
    println!("KVM: {}", if info.kvm { "available (/dev/kvm)" } else { "unavailable (/dev/kvm)" });
    for (label, value) in [
        ("qemu-system-x86_64", &info.qemu_system),
        ("qemu-img", &info.qemu_img),
        ("virsh", &info.virsh),
        ("docker", &info.docker),
        ("flatpak", &info.flatpak),
        ("appimagetool", &info.appimagetool),
        ("systemctl", &info.systemctl),
    ] {
        match value {
            Some(v) => println!("  {label:<19} {v}"),
            None => println!("  {label:<19} missing"),
        }
    }
    match &info.docker_server {
        Some(v) => println!("  {:<19} {v}", "docker daemon"),
        None => println!("  {:<19} {}", "docker daemon", if info.docker.is_some() { "not reachable" } else { "n/a" }),
    }
    for note in &info.notes {
        println!("note: {note}");
    }
}

/// One qcow2 disk in the VM directory.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VmInfo {
    pub name: String,
    pub disk: String,
    pub size_bytes: u64,
}

fn list_disks(dir: &Path) -> Vec<VmInfo> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut vms: Vec<VmInfo> = rd
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_string_lossy().to_string();
            let stem = name.strip_suffix(".qcow2")?.to_string();
            let size_bytes = e.metadata().map(|m| m.len()).unwrap_or(0);
            Some(VmInfo { name: stem, disk: tools::display_path(&path), size_bytes })
        })
        .collect();
    vms.sort_by(|a, b| a.name.cmp(&b.name));
    vms
}

fn libvirt_domains() -> Vec<String> {
    let Some(virsh) = tools::which("virsh") else {
        return Vec::new();
    };
    let Some(text) = tools::run_text(&virsh, &["list", "--all", "--name"]) else {
        return Vec::new();
    };
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// `platform-dev linux vm list`
pub fn cmd_vm_list(json: bool) -> Result<(), CliError> {
    let dir = vm_dir();
    let vms = list_disks(&dir);
    let domains = libvirt_domains();
    let info = probe();
    if json {
        let v = serde_json::json!({
            "vm_dir": tools::display_path(&dir),
            "kvm": info.kvm,
            "vms": vms,
            "libvirt_domains": domains,
            "tools": info,
        });
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return Ok(());
    }
    println!("vm dir: {}", tools::display_path(&dir));
    println!("KVM: {}", if info.kvm { "available" } else { "unavailable" });
    if vms.is_empty() {
        println!("VMs: none (create one: platform-dev linux vm create --name NAME --iso FILE)");
    } else {
        println!("{:<20} {:>12}  DISK", "NAME", "SIZE");
        for vm in &vms {
            println!("{:<20} {:>10} G  {}", vm.name, vm.size_bytes / (1024 * 1024 * 1024), vm.disk);
        }
    }
    if !domains.is_empty() {
        println!("libvirt domains: {}", domains.join(", "));
    }
    print_tools(&info);
    Ok(())
}

/// Options for `linux vm create`.
#[derive(Debug, Clone)]
pub struct CreateOpts {
    pub name: String,
    pub iso: PathBuf,
    pub disk_gb: u32,
    pub mem_mb: u32,
    pub cpus: u32,
    pub dry_run: bool,
}

/// `platform-dev linux vm create --name NAME --iso FILE`
pub fn cmd_vm_create(opts: &CreateOpts) -> Result<(), CliError> {
    if !tools::safe_name(&opts.name) {
        return Err(CliError::usage(format!(
            "invalid VM name '{}': use letters, digits, '.', '_' or '-' (no leading dot or dash)",
            opts.name
        )));
    }
    if opts.disk_gb == 0 {
        return Err(CliError::usage("--disk-gb must be at least 1"));
    }
    if !opts.iso.is_file() {
        return Err(CliError::failed(format!("installer image not found: {}", opts.iso.display())));
    }
    let dir = vm_dir();
    fs::create_dir_all(&dir).map_err(|e| CliError::failed(format!("create {}: {e}", dir.display())))?;
    let disk = dir.join(format!("{}.qcow2", opts.name));
    if disk.exists() {
        return Err(CliError::failed(format!(
            "refusing to overwrite existing disk {}; pick another --name or move the old disk",
            disk.display()
        )));
    }
    let qemu_img = tools::which("qemu-img")
        .ok_or_else(|| CliError::failed("qemu-img not found: install qemu-utils (sudo apt install qemu-utils)"))?;
    let args = vec![
        "create".to_string(),
        "-f".to_string(),
        "qcow2".to_string(),
        disk.display().to_string(),
        format!("{}G", opts.disk_gb),
    ];
    if opts.dry_run {
        println!("{}", tools::format_command(&qemu_img, &args));
        return Ok(());
    }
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
    println!("created {} ({} GiB)", disk.display(), opts.disk_gb);
    println!(
        "next: platform-dev linux vm run --name {} --iso {} --mem-mb {} --cpus {}",
        opts.name,
        opts.iso.display(),
        opts.mem_mb,
        opts.cpus
    );
    println!("iso: {} (kept for install; pass it again to `vm run` only while installing)", opts.iso.display());
    Ok(())
}

/// Options for `linux vm run`.
#[derive(Debug, Clone)]
pub struct RunOpts {
    pub name: String,
    pub iso: Option<PathBuf>,
    pub mem_mb: u32,
    pub cpus: u32,
    pub display: String,
    pub dry_run: bool,
}

/// Build `qemu-system-x86_64` argv. Pure so tests can check the KVM and ISO branches.
pub fn build_run_args(
    name: &str,
    mem_mb: u32,
    cpus: u32,
    disk: &Path,
    iso: Option<&Path>,
    kvm: bool,
    display: &str,
) -> Vec<String> {
    let mut a: Vec<String> =
        vec!["-name".into(), name.into(), "-m".into(), mem_mb.to_string(), "-smp".into(), cpus.to_string()];
    if kvm {
        a.extend(["-enable-kvm".into(), "-cpu".into(), "host".into()]);
    } else {
        a.extend(["-cpu".into(), "qemu64".into()]);
    }
    a.extend(["-drive".into(), format!("file={},if=virtio,format=qcow2", disk.display())]);
    if let Some(iso) = iso {
        a.extend(["-cdrom".into(), iso.display().to_string(), "-boot".into(), "d".into()]);
    }
    a.extend(["-nic".into(), "user,model=virtio-net-pci".into(), "-display".into(), display.into()]);
    a
}

/// `platform-dev linux vm run --name NAME`
pub fn cmd_vm_run(opts: &RunOpts) -> Result<(), CliError> {
    if !tools::safe_name(&opts.name) {
        return Err(CliError::usage(format!("invalid VM name '{}'", opts.name)));
    }
    if !matches!(opts.display.as_str(), "gtk" | "sdl" | "none") {
        return Err(CliError::usage(format!("invalid --display '{}' (gtk | sdl | none)", opts.display)));
    }
    let dir = vm_dir();
    let disk = dir.join(format!("{}.qcow2", opts.name));
    if !disk.is_file() {
        return Err(CliError::failed(format!(
            "no disk for VM '{}' at {}; create it: platform-dev linux vm create --name {} --iso <iso>",
            opts.name,
            disk.display(),
            opts.name
        )));
    }
    if let Some(iso) = &opts.iso {
        if !iso.is_file() {
            return Err(CliError::failed(format!("installer image not found: {}", iso.display())));
        }
    }
    let qemu = tools::which("qemu-system-x86_64").ok_or_else(|| {
        CliError::failed("qemu-system-x86_64 not found: install it (sudo apt install qemu-system-x86)")
    })?;
    let kvm = tools::kvm_available();
    let args = build_run_args(&opts.name, opts.mem_mb, opts.cpus, &disk, opts.iso.as_deref(), kvm, &opts.display);
    if opts.dry_run {
        println!("{}", tools::format_command(&qemu, &args));
        return Ok(());
    }
    if !kvm {
        eprintln!("note: KVM unavailable (/dev/kvm missing or not writable); running without acceleration (slow)");
    }
    let status = tools::run_inherit(&qemu, &args)?;
    if !status.success() {
        return Err(CliError::failed(format!("qemu-system-x86_64 exited with {status}")));
    }
    Ok(())
}

/// `platform-dev linux vm check`
pub fn cmd_vm_check(json: bool) -> Result<(), CliError> {
    let info = probe();
    if json {
        println!("{}", serde_json::to_string_pretty(&info).unwrap_or_default());
        return Ok(());
    }
    print_tools(&info);
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Docker distro sandbox: `platform-dev linux container run|list|stop`
// ---------------------------------------------------------------------------------------------

/// Options for `linux container run`.
#[derive(Debug, Clone)]
pub struct ContainerRunOpts {
    pub image: String,
    pub name: Option<String>,
    pub command: Vec<String>,
    pub detach: bool,
}

/// Build `docker run` argv. Pure so tests lock down the flag order.
pub fn container_run_args(opts: &ContainerRunOpts) -> Vec<String> {
    let mut a: Vec<String> = vec!["run".into(), "--rm".into()];
    if opts.detach {
        a.push("-d".into());
    }
    if let Some(name) = &opts.name {
        a.extend(["--name".into(), name.clone()]);
    }
    a.push(opts.image.clone());
    a.extend(opts.command.iter().cloned());
    a
}

/// Split a command string into argv tokens with quote awareness (single/double quotes).
/// The result is passed straight to `docker run` as argv — never to a shell.
pub fn split_command_line(input: &str) -> Result<Vec<String>, CliError> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for c in input.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    started = true;
                }
                c if c.is_whitespace() => {
                    if started || !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                        started = false;
                    }
                }
                _ => {
                    cur.push(c);
                    started = true;
                }
            },
        }
    }
    if quote.is_some() {
        return Err(CliError::usage("unterminated quote in --cmd"));
    }
    if started || !cur.is_empty() {
        out.push(cur);
    }
    Ok(out)
}

fn docker() -> Result<PathBuf, CliError> {
    tools::which("docker").ok_or_else(|| {
        CliError::failed(
            "docker not found: install Docker Engine (https://docs.docker.com/engine/install/) to run distro containers",
        )
    })
}

/// `platform-dev linux container run --image IMAGE [--name N] [--detach] [-- CMD...]`
pub fn cmd_container_run(opts: &ContainerRunOpts) -> Result<(), CliError> {
    if opts.image.is_empty() || opts.image.starts_with('-') {
        return Err(CliError::usage(format!("invalid image '{}': pass an image name like ubuntu:24.04", opts.image)));
    }
    if let Some(name) = &opts.name {
        if !tools::safe_name(name) {
            return Err(CliError::usage(format!("invalid container name '{name}'")));
        }
    }
    let docker = docker()?;
    let args = container_run_args(opts);
    let status = tools::run_inherit(&docker, &args)?;
    if !status.success() {
        return Err(CliError::failed(format!("docker run exited with {status}")));
    }
    Ok(())
}

/// `platform-dev linux container list [--json]`
pub fn cmd_container_list(json: bool) -> Result<(), CliError> {
    let docker = docker()?;
    if json {
        let out = tools::run_capture(&docker, &["ps", "-a", "--format", "{{json .}}"])?;
        if !out.status.success() {
            return Err(CliError::failed(format!("docker ps failed: {}", String::from_utf8_lossy(&out.stderr).trim())));
        }
        let containers: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| !l.trim().is_empty())
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .collect();
        let v = serde_json::json!({"containers": containers});
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return Ok(());
    }
    let status = tools::run_inherit(
        &docker,
        &[
            "ps".to_string(),
            "-a".to_string(),
            "--format".to_string(),
            "table {{.ID}}\t{{.Names}}\t{{.Image}}\t{{.Status}}".to_string(),
        ],
    )?;
    if !status.success() {
        return Err(CliError::failed(format!("docker ps exited with {status}")));
    }
    Ok(())
}

/// `platform-dev linux container stop --name N`
pub fn cmd_container_stop(name: &str) -> Result<(), CliError> {
    if !tools::safe_name(name) {
        return Err(CliError::usage(format!("invalid container name '{name}'")));
    }
    let docker = docker()?;
    let status = tools::run_inherit(&docker, &["stop".to_string(), name.to_string()])?;
    if !status.success() {
        return Err(CliError::failed(format!("docker stop {name} exited with {status}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_args_with_kvm_and_iso() {
        let args = build_run_args(
            "ubuntu",
            4096,
            2,
            Path::new("/vms/ubuntu.qcow2"),
            Some(Path::new("/isos/ubuntu.iso")),
            true,
            "gtk",
        );
        let joined = args.join(" ");
        assert!(joined.contains("-enable-kvm -cpu host"));
        assert!(joined.contains("-m 4096 -smp 2"));
        assert!(joined.contains("-drive file=/vms/ubuntu.qcow2,if=virtio,format=qcow2"));
        assert!(joined.contains("-cdrom /isos/ubuntu.iso -boot d"));
        assert!(joined.contains("-display gtk"));
    }

    #[test]
    fn run_args_without_kvm_or_iso() {
        let args = build_run_args("vm", 2048, 1, Path::new("/vms/vm.qcow2"), None, false, "none");
        let joined = args.join(" ");
        assert!(joined.contains("-cpu qemu64"));
        assert!(!joined.contains("-enable-kvm"));
        assert!(!joined.contains("-cdrom"));
        assert!(joined.contains("-display none"));
    }

    #[test]
    fn lists_qcow2_disks_only() {
        let dir = std::env::temp_dir().join(format!("platform-dev-linux-unit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("b.qcow2"), b"x").unwrap();
        fs::write(dir.join("a.qcow2"), b"xy").unwrap();
        fs::write(dir.join("notes.txt"), b"n").unwrap();
        let vms = list_disks(&dir);
        assert_eq!(vms.len(), 2);
        assert_eq!(vms[0].name, "a");
        assert_eq!(vms[0].size_bytes, 2);
        assert_eq!(vms[1].name, "b");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn container_run_argv() {
        let opts = ContainerRunOpts {
            image: "ubuntu:24.04".into(),
            name: Some("sandbox".into()),
            command: vec!["uname".into(), "-a".into()],
            detach: false,
        };
        assert_eq!(container_run_args(&opts), vec!["run", "--rm", "--name", "sandbox", "ubuntu:24.04", "uname", "-a"]);
        let opts = ContainerRunOpts { image: "debian:12".into(), name: None, command: vec![], detach: true };
        assert_eq!(container_run_args(&opts), vec!["run", "--rm", "-d", "debian:12"]);
    }

    #[test]
    fn split_command_line_is_quote_aware() {
        assert_eq!(split_command_line("uname -a").unwrap(), vec!["uname", "-a"]);
        assert_eq!(split_command_line("sh -c 'echo hi there' x").unwrap(), vec!["sh", "-c", "echo hi there", "x"]);
        assert_eq!(split_command_line("  echo  \"a b\"  ").unwrap(), vec!["echo", "a b"]);
        assert_eq!(split_command_line("").unwrap(), Vec::<String>::new());
        assert_eq!(split_command_line("echo 'unterminated").unwrap_err().code, tools::EXIT_USAGE);
    }
}
