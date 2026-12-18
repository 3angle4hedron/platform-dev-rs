//! Windows: check and set up the `x86_64-pc-windows-gnu` Rust cross toolchain (rustup target +
//! mingw linker), cross-compile with cargo, and run `.exe` binaries under Wine.
//!
//! Windows VMs (QEMU/virt-manager) are handled by the Linux VM helper; MSIX packaging and
//! PowerShell notes live in the bundled Windows skill.

use std::env;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tools::{self, CliError};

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
}
