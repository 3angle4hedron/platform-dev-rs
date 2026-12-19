//! `platform-dev doctor` and `platform-dev targets`: report what is actually installed on this
//! host for each platform, never guessing.

use serde::{Deserialize, Serialize};

use crate::android::{AndroidInfo, Sdk};
use crate::apple::{self, AppleInfo};
use crate::linux::{self, LinuxInfo};
use crate::tools::{self, CliError};
use crate::windows::{self, WindowsInfo};
use crate::VERSION;

/// Host summary in the doctor JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostInfo {
    pub os: String,
    pub arch: String,
    pub macos: bool,
}

/// Full doctor report (`doctor --json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub tool: String,
    pub version: String,
    pub host: HostInfo,
    pub android: AndroidInfo,
    pub apple: AppleInfo,
    pub windows: WindowsInfo,
    pub linux: LinuxInfo,
}

/// Collect the doctor report for this host.
pub fn report(sdk: &Sdk) -> DoctorReport {
    DoctorReport {
        tool: "platform-dev".to_string(),
        version: VERSION.to_string(),
        host: HostInfo {
            os: tools::host_os().to_string(),
            arch: tools::host_arch().to_string(),
            macos: tools::is_macos(),
        },
        android: sdk.info(),
        apple: apple::probe(),
        windows: windows::probe(),
        linux: linux::probe(),
    }
}

fn opt_tool(label: &str, value: &Option<String>, hint: &str) {
    match value {
        Some(v) => println!("  {label:<14} ok      {v}"),
        None => println!("  {label:<14} missing ({hint})"),
    }
}

/// `platform-dev doctor`
pub fn cmd_doctor(sdk: &Sdk, json: bool) -> Result<(), CliError> {
    let r = report(sdk);
    if json {
        println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
        return Ok(());
    }
    println!("platform-dev {} — {} {}", r.version, r.host.os, r.host.arch);
    println!("Android  {} [{}]", r.android.sdk, if r.android.sdk_exists { "found" } else { "directory missing" });
    opt_tool("adb", &r.android.adb, "sdkmanager 'platform-tools'");
    opt_tool("emulator", &r.android.emulator, "sdkmanager emulator");
    opt_tool("avdmanager", &r.android.avdmanager, "sdkmanager 'cmdline-tools;latest'");
    opt_tool("sdkmanager", &r.android.sdkmanager, "sdkmanager 'cmdline-tools;latest'");
    match &r.android.ndk {
        Some(p) => println!("  {:<14} ok      {p}", "ndk"),
        None => println!("  {:<14} missing (sdkmanager 'ndk;27.0.12077973')", "ndk"),
    }
    match &r.android.latest_build_tools {
        Some(v) => println!("  {:<14} ok      {v}", "build-tools"),
        None => println!("  {:<14} missing (sdkmanager 'build-tools;36.1.0')", "build-tools"),
    }
    println!(
        "  {:<14} {}",
        "platforms",
        if r.android.platforms.is_empty() { "none".to_string() } else { r.android.platforms.join(", ") }
    );
    println!(
        "  {:<14} {}",
        "system-images",
        if r.android.system_images.is_empty() { "none".to_string() } else { r.android.system_images.join(", ") }
    );
    println!(
        "  {:<14} {} (source: {})",
        "avds",
        if r.android.avds.is_empty() { "none".to_string() } else { r.android.avds.join(", ") },
        r.android.avds_source
    );
    opt_tool("scrcpy", &r.android.scrcpy, "scrcpy 2+ (apt 1.25 fails on Android 17); see `platform-dev phone mirror`");
    if r.apple.available {
        println!("Apple    available (Xcode + simctl)");
    } else {
        println!("Apple    unavailable — {}", r.apple.reason.as_deref().unwrap_or("not available on this host"));
    }
    println!(
        "Windows  target {} {}",
        r.windows.rust_target,
        if r.windows.rust_target_installed { "installed" } else { "missing" }
    );
    opt_tool("mingw gcc", &r.windows.mingw_gcc, "sudo apt install gcc-mingw-w64-x86-64");
    opt_tool("mingw ld", &r.windows.mingw_ld, "sudo apt install gcc-mingw-w64-x86-64");
    opt_tool("wine", &r.windows.wine, "sudo apt install wine64");
    opt_tool("qemu-system", &r.linux.qemu_system, "sudo apt install qemu-system-x86");
    opt_tool("qemu-img", &r.linux.qemu_img, "sudo apt install qemu-utils");
    opt_tool("docker", &r.linux.docker, "install Docker Engine");
    match &r.linux.docker_server {
        Some(v) => println!("  {:<14} ok      daemon {v}", "docker-server"),
        None => {
            println!("  {:<14} {}", "docker-server", if r.linux.docker.is_some() { "not reachable" } else { "missing" })
        }
    }
    opt_tool("flatpak", &r.linux.flatpak, "sudo apt install flatpak flatpak-builder");
    opt_tool("appimagetool", &r.linux.appimagetool, "download AppImageKit appimagetool");
    opt_tool("systemctl", &r.linux.systemctl, "systemd not installed");
    println!(
        "Linux    KVM {}",
        if r.linux.kvm { "available (/dev/kvm)" } else { "unavailable (/dev/kvm missing or not writable)" }
    );
    for note in r.windows.notes.iter().chain(r.linux.notes.iter()).chain(r.apple.notes.iter()) {
        println!("note: {note}");
    }
    Ok(())
}

/// One row of `platform-dev targets`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetRow {
    pub platform: String,
    pub available: bool,
    pub toolchain: String,
    pub summary: String,
}

fn rust_targets_installed() -> Vec<String> {
    tools::which("rustup")
        .and_then(|r| tools::run_text(&r, &["target", "list", "--installed"]))
        .map(|t| windows::parse_installed_targets(&t))
        .unwrap_or_default()
}

/// Build the `targets` rows for this host.
pub fn targets(sdk: &Sdk) -> Vec<TargetRow> {
    let installed = rust_targets_installed();
    let mut rows = Vec::new();

    let a = sdk.info();
    let android_rust = installed.iter().any(|t| t == "aarch64-linux-android");
    let android_ok = a.sdk_exists && a.adb.is_some() && a.emulator.is_some();
    rows.push(TargetRow {
        platform: "android".to_string(),
        available: android_ok,
        toolchain: format!(
            "aarch64-linux-android ({})",
            if android_rust { "rust target installed" } else { "rust target missing" }
        ),
        summary: format!(
            "sdk {}, {} AVD(s), {} system image(s), ndk {}",
            if a.sdk_exists { "found" } else { "missing" },
            a.avds.len(),
            a.system_images.len(),
            a.ndk.as_deref().unwrap_or("missing")
        ),
    });

    let ap = apple::probe();
    rows.push(TargetRow {
        platform: "apple".to_string(),
        available: ap.available,
        toolchain: "xcodebuild + xcrun simctl (macOS only)".to_string(),
        summary: if ap.available {
            "Xcode and simctl found".to_string()
        } else {
            ap.reason.clone().unwrap_or_else(|| "not available".to_string())
        },
    });

    let w = windows::probe();
    let win_rust = installed.iter().any(|t| t == windows::GNU_TARGET);
    rows.push(TargetRow {
        platform: "windows".to_string(),
        available: w.ready,
        toolchain: format!(
            "{} ({})",
            windows::GNU_TARGET,
            if win_rust { "rust target installed" } else { "rust target missing" }
        ),
        summary: if w.ready {
            format!("mingw gcc found, wine {}", if w.wine.is_some() { "found" } else { "missing" })
        } else {
            w.notes.join("; ")
        },
    });

    let l = linux::probe();
    let native = tools::host_os() == "linux";
    rows.push(TargetRow {
        platform: "linux".to_string(),
        available: native || l.qemu_system.is_some(),
        toolchain: format!("{}-unknown-linux-gnu", tools::host_arch()),
        summary: format!(
            "{}, qemu {}, kvm {}, docker {}, flatpak {}",
            if native { "native host" } else { "host is not Linux" },
            if l.qemu_system.is_some() { "found" } else { "missing" },
            if l.kvm { "available" } else { "unavailable" },
            if l.docker.is_some() { "found" } else { "missing" },
            if l.flatpak.is_some() { "found" } else { "missing" }
        ),
    });
    rows
}

/// `platform-dev targets`
pub fn cmd_targets(sdk: &Sdk, json: bool) -> Result<(), CliError> {
    let rows = targets(sdk);
    if json {
        let v = serde_json::json!({
            "host": {"os": tools::host_os(), "arch": tools::host_arch()},
            "targets": rows,
        });
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return Ok(());
    }
    println!("{:<9} {:<9} {:<44} STATUS", "PLATFORM", "HERE", "TOOLCHAIN");
    for r in &rows {
        println!("{:<9} {:<9} {:<44} {}", r.platform, if r.available { "yes" } else { "no" }, r.toolchain, r.summary);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_always_lists_four_platforms() {
        let dir = std::env::temp_dir().join(format!("platform-dev-doctor-unit-{}", std::process::id()));
        let sdk = Sdk::with_root(dir);
        let rows = targets(&sdk);
        let names: Vec<&str> = rows.iter().map(|r| r.platform.as_str()).collect();
        assert_eq!(names, vec!["android", "apple", "windows", "linux"]);
        // Linux is native on this test host; Apple is only available on macOS.
        let linux = rows.iter().find(|r| r.platform == "linux").unwrap();
        assert_eq!(linux.available, tools::host_os() == "linux");
        let apple = rows.iter().find(|r| r.platform == "apple").unwrap();
        assert_eq!(apple.available, tools::is_macos() && apple::probe().available);
    }
}
