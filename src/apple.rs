//! Apple platforms: Xcode / iOS Simulator on macOS (`xcrun simctl`), honest host checks on
//! Linux/Windows, and SwiftUI/C project scaffolding that works on any host.
//!
//! There is no way to run Xcode or the iOS Simulator on Linux: Apple's toolchain and SDKs are
//! macOS-only, and QEMU cannot legally or practically emulate macOS/iOS on non-Apple hardware.
//! Commands that need macOS return exit code 3 with that reason.
//!
//! `apple vm` is a separate, honest QEMU orchestrator for x86_64 macOS on Linux/KVM: it prepares
//! the OVMF + OpenCore + Apple-SMC argv around an Apple recovery/installer image the user
//! supplies. It downloads nothing (Apple's licence only allows macOS virtualization on Apple
//! hardware, and macOS images are not redistributable) and refuses to "boot" when OpenCore, OVMF
//! or the OSK string is missing.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::tools::{self, CliError};
use crate::vm::{self, VmMeta};

/// Inventory of Apple tooling on this host.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppleInfo {
    pub available: bool,
    pub host: String,
    pub platform: String,
    pub reason: Option<String>,
    pub xcode_select: Option<String>,
    pub xcodebuild: Option<String>,
    pub xcrun: Option<String>,
    pub simctl: Option<String>,
    pub swift: Option<String>,
    pub codesign: Option<String>,
    /// Headless test hosts (CI) have no Simulator GUI but can still use `simctl` with a booted device.
    pub notes: Vec<String>,
}

fn reason_unavailable() -> String {
    format!("requires a macOS host with Xcode (xcodebuild / xcrun simctl); this host is {}", tools::host_os())
}

fn unavailable_message(action: &str) -> String {
    format!(
        "{action} {}. The iOS simulator and Xcode only run on macOS; QEMU cannot legally or practically emulate macOS/iOS on non-Apple hardware. Build and run on a Mac or a macOS CI runner (macos-latest).",
        reason_unavailable()
    )
}

/// Probe Apple tooling. On non-macOS hosts every tool is `None` and `available` is false.
pub fn probe() -> AppleInfo {
    let mut info = AppleInfo {
        available: false,
        host: tools::host_os().to_string(),
        platform: "apple".to_string(),
        reason: None,
        xcode_select: None,
        xcodebuild: None,
        xcrun: None,
        simctl: None,
        swift: None,
        codesign: None,
        notes: Vec::new(),
    };
    if !tools::is_macos() {
        info.reason = Some(reason_unavailable());
        info.notes
            .push("scaffolding works on any host: platform-dev apple scaffold <ios-swiftui|macos-swiftui|swift-cli|c> NAME --out DIR".to_string());
        info.notes.push(
            "macOS VM orchestrator (unsupported by Apple): platform-dev apple vm ... needs KVM, OVMF, OpenCore, an OSK string and a user-supplied Apple recovery image; nothing is downloaded"
                .to_string(),
        );
        return info;
    }
    let xcode_select_path = tools::which("xcode-select");
    let dev_dir = xcode_select_path.as_ref().and_then(|p| tools::run_text(p, &["-p"]));
    let xcodebuild_path = tools::which("xcodebuild")
        .or_else(|| dev_dir.as_ref().map(|d| Path::new(d).join("usr/bin/xcodebuild")).filter(|p| p.is_file()));
    let xcrun_path = tools::which("xcrun");
    let simctl_path = xcrun_path.as_ref().and_then(|xc| tools::run_text(xc, &["--find", "simctl"]));
    info.xcode_select = dev_dir;
    info.xcodebuild = xcodebuild_path.as_ref().map(|p| tools::display_path(p));
    info.xcrun = xcrun_path.as_ref().map(|p| tools::display_path(p));
    info.simctl = simctl_path;
    info.swift = tools::which("swift").map(|p| tools::display_path(&p));
    info.codesign = tools::which("codesign").map(|p| tools::display_path(&p));
    info.available = xcrun_path.is_some() && info.simctl.is_some() && xcodebuild_path.is_some();
    if !info.available {
        info.reason = Some(
            "Xcode tools not found: install Xcode, then `sudo xcode-select -s /Applications/Xcode.app` and accept the license (`sudo xcodebuild -license accept`)".to_string(),
        );
    }
    if env::var_os("CI").is_some() {
        info.notes.push("CI environment: boot a simulator with `xcrun simctl boot` and use `simctl io ... screenshot` instead of the Simulator GUI".to_string());
    }
    info
}

/// `platform-dev apple check`
pub fn cmd_check(json: bool) -> Result<(), CliError> {
    let info = probe();
    if json {
        println!("{}", serde_json::to_string_pretty(&info).unwrap_or_default());
        return Ok(());
    }
    println!("host: {}", info.host);
    if info.available {
        println!("apple tools: available (Xcode + simctl)");
    } else {
        println!("apple tools: unavailable — {}", info.reason.as_deref().unwrap_or("unknown reason"));
    }
    for (label, value) in [
        ("xcode-select", &info.xcode_select),
        ("xcodebuild", &info.xcodebuild),
        ("xcrun", &info.xcrun),
        ("simctl", &info.simctl),
        ("swift", &info.swift),
        ("codesign", &info.codesign),
    ] {
        match value {
            Some(v) => println!("  {label:<13} ok    {v}"),
            None => println!("  {label:<13} missing"),
        }
    }
    for note in &info.notes {
        println!("note: {note}");
    }
    Ok(())
}

fn ensure_macos(action: &str) -> Result<(), CliError> {
    if tools::is_macos() {
        Ok(())
    } else {
        Err(CliError::unsupported(unavailable_message(action)))
    }
}

fn xcrun() -> Result<PathBuf, CliError> {
    tools::which("xcrun").ok_or_else(|| {
        CliError::failed("xcrun not found; install the Xcode command line tools: xcode-select --install")
    })
}

fn simctl(args: &[String]) -> Result<std::process::Output, CliError> {
    let xc = xcrun()?;
    let mut full = vec!["simctl".to_string()];
    full.extend(args.iter().cloned());
    tools::run_capture(&xc, &tools::as_strs(&full))
}

/// One simulator device from `xcrun simctl list devices --json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SimDevice {
    pub name: String,
    pub udid: String,
    pub state: String,
    pub runtime: String,
    pub available: bool,
}

/// Parse the `simctl list devices --json` structure.
pub fn parse_sim_devices(v: &serde_json::Value) -> Vec<SimDevice> {
    let mut out = Vec::new();
    let Some(map) = v.get("devices").and_then(|d| d.as_object()) else {
        return out;
    };
    for (runtime_key, list) in map {
        let runtime =
            runtime_key.strip_prefix("com.apple.CoreSimulator.SimRuntime.").unwrap_or(runtime_key).to_string();
        let Some(arr) = list.as_array() else { continue };
        for d in arr {
            let Some(udid) = d.get("udid").and_then(|x| x.as_str()) else {
                continue;
            };
            out.push(SimDevice {
                name: d.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                udid: udid.to_string(),
                state: d.get("state").and_then(|x| x.as_str()).unwrap_or("unknown").to_string(),
                runtime: runtime.clone(),
                available: d.get("isAvailable").and_then(|x| x.as_bool()).unwrap_or(true),
            });
        }
    }
    out.sort_by(|a, b| a.runtime.cmp(&b.runtime).then_with(|| a.name.cmp(&b.name)));
    out
}

/// `platform-dev apple sim list`
pub fn cmd_sim_list(only_available: bool, json: bool) -> Result<(), CliError> {
    if !tools::is_macos() {
        if json {
            let v = serde_json::json!({
                "available": false,
                "host": tools::host_os(),
                "reason": reason_unavailable(),
            });
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        }
        return Err(CliError::unsupported(unavailable_message("apple sim list")));
    }
    ensure_macos("apple sim list")?;
    let out = simctl(&["list".to_string(), "devices".to_string(), "--json".to_string()])?;
    if !out.status.success() {
        return Err(CliError::failed(format!(
            "xcrun simctl list failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| CliError::failed(format!("simctl JSON parse failed: {e}")))?;
    let mut devices = parse_sim_devices(&v);
    if only_available {
        devices.retain(|d| d.available);
    }
    if json {
        let out = serde_json::json!({
            "available": true,
            "host": tools::host_os(),
            "devices": devices,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
        return Ok(());
    }
    if devices.is_empty() {
        println!("no simulator devices (install a simulator runtime in Xcode > Settings > Platforms)");
        return Ok(());
    }
    println!("{:<18} {:<13} {:<38} NAME", "RUNTIME", "STATE", "UDID");
    for d in &devices {
        println!("{:<18} {:<13} {:<38} {}", d.runtime, d.state, d.udid, d.name);
    }
    Ok(())
}

/// `platform-dev apple sim boot <udid>`
pub fn cmd_sim_boot(udid: &str, wait: bool, open_app: bool) -> Result<(), CliError> {
    ensure_macos("apple sim boot")?;
    let out = simctl(&["boot".to_string(), udid.to_string()])?;
    if !out.status.success() {
        return Err(CliError::failed(format!(
            "simctl boot {udid} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    if wait {
        let out = simctl(&["bootstatus".to_string(), udid.to_string(), "-b".to_string()])?;
        if !out.status.success() {
            return Err(CliError::failed(format!(
                "simctl bootstatus {udid} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
    }
    if open_app {
        let opener = tools::which("open")
            .ok_or_else(|| CliError::failed("`open` not found; open the Simulator app manually"))?;
        let status = tools::run_inherit(&opener, &["-a".to_string(), "Simulator".to_string()])?;
        if !status.success() {
            return Err(CliError::failed(format!("open -a Simulator exited with {status}")));
        }
    }
    println!("booted simulator {udid}");
    Ok(())
}

/// `platform-dev apple sim screenshot <out> [--udid UDID]`
pub fn cmd_sim_screenshot(out: &Path, udid: Option<&str>) -> Result<(), CliError> {
    ensure_macos("apple sim screenshot")?;
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| CliError::failed(format!("cannot create {}: {e}", parent.display())))?;
        }
    }
    let target = udid.unwrap_or("booted");
    let out_res = simctl(&["io".to_string(), target.to_string(), "screenshot".to_string(), out.display().to_string()])?;
    if !out_res.status.success() {
        return Err(CliError::failed(format!(
            "simctl io {target} screenshot failed: {}",
            String::from_utf8_lossy(&out_res.stderr).trim()
        )));
    }
    let bytes = fs::metadata(out).map(|m| m.len()).unwrap_or(0);
    if bytes == 0 {
        return Err(CliError::failed(format!("screenshot {} is empty", out.display())));
    }
    println!("saved {} ({bytes} bytes) from {target}", out.display());
    Ok(())
}

/// `platform-dev apple sim install <app> [--udid UDID]`
pub fn cmd_sim_install(app: &Path, udid: Option<&str>) -> Result<(), CliError> {
    ensure_macos("apple sim install")?;
    if !app.exists() {
        return Err(CliError::failed(format!("app bundle not found: {}", app.display())));
    }
    let target = udid.unwrap_or("booted");
    let out = simctl(&["install".to_string(), target.to_string(), app.display().to_string()])?;
    if !out.status.success() {
        return Err(CliError::failed(format!(
            "simctl install failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    println!("installed {} on {target}", app.display());
    Ok(())
}

/// `platform-dev apple sim launch <bundle> [--udid UDID]`
pub fn cmd_sim_launch(bundle: &str, udid: Option<&str>) -> Result<(), CliError> {
    ensure_macos("apple sim launch")?;
    let target = udid.unwrap_or("booted");
    let out = simctl(&["launch".to_string(), target.to_string(), bundle.to_string()])?;
    if !out.status.success() {
        return Err(CliError::failed(format!("simctl launch failed: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    let pid = String::from_utf8_lossy(&out.stdout).trim().to_string();
    println!("launched {bundle} on {target} ({pid})");
    Ok(())
}

/// `platform-dev apple sim shutdown [--udid UDID]`
pub fn cmd_sim_shutdown(udid: Option<&str>) -> Result<(), CliError> {
    ensure_macos("apple sim shutdown")?;
    let target = udid.unwrap_or("all");
    let out = simctl(&["shutdown".to_string(), target.to_string()])?;
    if !out.status.success() {
        return Err(CliError::failed(format!(
            "simctl shutdown failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    println!("shut down {target}");
    Ok(())
}

/// Validate a scaffold project name: ASCII letter first, then letters, digits or underscore.
pub fn validate_project_name(name: &str) -> Result<(), CliError> {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => {
            return Err(CliError::usage(format!(
                "invalid project name '{name}': start with an ASCII letter (letters, digits, underscore)"
            )))
        }
    }
    if chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        Ok(())
    } else {
        Err(CliError::usage(format!("invalid project name '{name}': only letters, digits and underscore are allowed")))
    }
}

fn write_new(path: &Path, content: &str) -> Result<(), CliError> {
    if path.exists() {
        return Err(CliError::failed(format!(
            "refusing to overwrite existing file {} (choose another --out)",
            path.display()
        )));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| CliError::failed(format!("create {}: {e}", parent.display())))?;
    }
    fs::write(path, content).map_err(|e| CliError::failed(format!("write {}: {e}", path.display())))
}

fn swiftui_app(name: &str) -> String {
    format!(
        "import SwiftUI\n\n@main\nstruct {name}App: App {{\n    var body: some Scene {{\n        WindowGroup {{\n            ContentView()\n        }}\n    }}\n}}\n"
    )
}

fn swiftui_content(name: &str) -> String {
    format!(
        "import SwiftUI\n\nstruct ContentView: View {{\n    var body: some View {{\n        VStack(spacing: 12) {{\n            Text(\"{name}\")\n                .font(.largeTitle.bold())\n            Text(\"Scaffolded by platform-dev-rs\")\n                .foregroundStyle(.secondary)\n        }}\n        .padding()\n    }}\n}}\n\n#Preview {{\n    ContentView()\n}}\n"
    )
}

/// Write a project scaffold into `out`. Returns the list of created files and a next-step hint.
pub fn scaffold(kind: &str, name: &str, out: &Path) -> Result<(Vec<PathBuf>, String), CliError> {
    validate_project_name(name)?;
    let lower = name.to_ascii_lowercase();
    let mut files: Vec<PathBuf> = Vec::new();
    let next;
    match kind {
        "ios-swiftui" => {
            let dir = out.join(format!("Sources/{name}Core"));
            let package = format!(
                "// swift-tools-version: 5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"{name}\",\n    platforms: [.iOS(.v17)],\n    products: [\n        .library(name: \"{name}Core\", targets: [\"{name}Core\"])\n    ],\n    targets: [\n        .target(name: \"{name}Core\", path: \"Sources/{name}Core\")\n    ]\n)\n"
            );
            let project_yml = format!(
                "name: {name}\noptions:\n  bundleIdPrefix: com.example\n  deploymentTarget:\n    iOS: \"17.0\"\ntargets:\n  {name}:\n    type: application\n    platform: iOS\n    sources:\n      - Sources/{name}Core\n    settings:\n      base:\n        PRODUCT_BUNDLE_IDENTIFIER: com.example.{lower}\n        GENERATE_INFOPLIST_FILE: YES\n        INFOPLIST_KEY_UILaunchScreen_Generation: YES\n        SWIFT_VERSION: 5.9\n"
            );
            let readme = format!(
                "# {name} (iOS SwiftUI)\n\nGenerated by platform-dev-rs. Build on macOS with Xcode / XcodeGen:\n\n```sh\nbrew install xcodegen\nxcodegen generate\nxcodebuild -project {name}.xcodeproj -scheme {name} -sdk iphonesimulator \\\n  -destination 'platform=iOS Simulator,name=iPhone 15' build\nxcrun simctl boot 'iPhone 15'\nxcrun simctl install booted build/Build/Products/Debug-iphonesimulator/{name}.app\nxcrun simctl launch booted com.example.{lower}\n```\n\nLinux hosts can edit and test pure Swift logic with `swift test`, but the iOS simulator needs macOS.\n"
            );
            for (path, body) in [
                (out.join("Package.swift"), package),
                (out.join("project.yml"), project_yml),
                (dir.join("App.swift"), swiftui_app(name)),
                (dir.join("ContentView.swift"), swiftui_content(name)),
                (out.join("README.md"), readme),
            ] {
                write_new(&path, &body)?;
                files.push(path);
            }
            next = format!(
                "on macOS: cd {} && xcodegen generate && xcodebuild -project {name}.xcodeproj -scheme {name} -destination 'platform=iOS Simulator,name=iPhone 15' build",
                out.display()
            );
        }
        "macos-swiftui" => {
            let dir = out.join(format!("Sources/{name}"));
            let package = format!(
                "// swift-tools-version: 5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"{name}\",\n    platforms: [.macOS(.v13)],\n    targets: [\n        .executableTarget(name: \"{name}\", path: \"Sources/{name}\")\n    ]\n)\n"
            );
            let readme = format!(
                "# {name} (macOS SwiftUI)\n\nGenerated by platform-dev-rs. On macOS:\n\n```sh\nswift run            # launch the app window\nswift build -c release\n```\n\nTo ship a .app bundle, wrap `swift build -c release` output in `{name}.app/Contents/MacOS/` with an Info.plist, then sign: `codesign --force --deep --sign - {name}.app`.\n"
            );
            for (path, body) in [
                (out.join("Package.swift"), package),
                (dir.join("App.swift"), swiftui_app(name)),
                (dir.join("ContentView.swift"), swiftui_content(name)),
                (out.join("README.md"), readme),
            ] {
                write_new(&path, &body)?;
                files.push(path);
            }
            next = format!("on macOS: cd {} && swift run", out.display());
        }
        "swift-cli" => {
            let package = format!(
                "// swift-tools-version: 5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"{name}\",\n    platforms: [.macOS(.v13)],\n    targets: [\n        .executableTarget(name: \"{name}\", path: \"Sources/{name}\")\n    ]\n)\n"
            );
            let main = format!("import Foundation\n\nprint(\"hello from {name}\")\n");
            let readme = format!(
                "# {name} (Swift CLI)\n\nGenerated by platform-dev-rs. On macOS:\n\n```sh\nswift run\nswift build -c release\n```\n"
            );
            for (path, body) in [
                (out.join("Package.swift"), package),
                (out.join(format!("Sources/{name}/main.swift")), main),
                (out.join("README.md"), readme),
            ] {
                write_new(&path, &body)?;
                files.push(path);
            }
            next = format!("on macOS: cd {} && swift run", out.display());
        }
        "c" => {
            let main = format!(
                "#include <stdio.h>\n\nint main(void) {{\n    printf(\"hello from {name}\\n\");\n    return 0;\n}}\n"
            );
            let makefile = format!(
                "CC ?= clang\nCFLAGS ?= -Wall -Wextra -O2\n\nall: {name}\n\n{name}: main.c\n\t$(CC) $(CFLAGS) -o $@ $<\n\nclean:\n\trm -f {name}\n"
            );
            let readme = format!(
                "# {name} (C)\n\nGenerated by platform-dev-rs.\n\n```sh\nmake            # builds ./{name} with clang (or cc)\n./{name}\n```\n\nOn macOS, if you distribute the binary, sign or notarise it: `codesign --force --sign - {name}` (ad-hoc) or with a Developer ID identity.\n"
            );
            for (path, body) in
                [(out.join("main.c"), main), (out.join("Makefile"), makefile), (out.join("README.md"), readme)]
            {
                write_new(&path, &body)?;
                files.push(path);
            }
            next = format!("cd {} && make && ./{name}", out.display());
        }
        other => {
            return Err(CliError::usage(format!(
                "unknown scaffold kind '{other}' (ios-swiftui | macos-swiftui | swift-cli | c)"
            )))
        }
    }
    Ok((files, next))
}

/// `platform-dev apple scaffold <kind> <name> --out DIR`
pub fn cmd_scaffold(kind: &str, name: &str, out: &Path) -> Result<(), CliError> {
    let (files, next) = scaffold(kind, name, out)?;
    println!("scaffolded {kind} {name} in {}", out.display());
    for f in &files {
        println!("  {}", f.display());
    }
    println!("next: {next}");
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// macOS VM orchestrator (QEMU/KVM + OVMF + OpenCore) — honest: user supplies Apple's image
// ---------------------------------------------------------------------------------------------

/// Root for macOS VM directories: `$PLATFORM_DEV_MACOS_VM_DIR` or `~/vms/macos`.
pub fn vm_root() -> PathBuf {
    if let Some(v) = env::var_os("PLATFORM_DEV_MACOS_VM_DIR") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    tools::home_dir().join("vms/macos")
}

fn resolve_vm_dir(name: &str, dir: Option<&Path>) -> PathBuf {
    match dir {
        Some(d) => d.to_path_buf(),
        None => vm_root().join(name),
    }
}

const APPLE_LICENCE_NOTE: &str = "macOS virtualization is only licensed by Apple on Apple-branded hardware. This tool never downloads macOS images; you supply your own Apple recovery/installer image and OpenCore image.";

/// Find OVMF code/vars firmware templates in the usual distro locations.
pub fn find_ovmf() -> (Option<PathBuf>, Option<PathBuf>) {
    let code_candidates = [
        "/usr/share/OVMF/OVMF_CODE_4M.fd",
        "/usr/share/ovmf/OVMF_CODE_4M.fd",
        "/usr/share/edk2/x64/OVMF_CODE.4m.fd",
        "/usr/share/OVMF/OVMF_CODE.fd",
        "/usr/share/edk2-ovmf/x64/OVMF_CODE.fd",
    ];
    let vars_candidates = [
        "/usr/share/OVMF/OVMF_VARS_4M.fd",
        "/usr/share/ovmf/OVMF_VARS_4M.fd",
        "/usr/share/edk2/x64/OVMF_VARS.4m.fd",
        "/usr/share/OVMF/OVMF_VARS.fd",
        "/usr/share/edk2-ovmf/x64/OVMF_VARS.fd",
    ];
    let code = code_candidates.iter().map(PathBuf::from).find(|p| p.is_file());
    let vars = vars_candidates.iter().map(PathBuf::from).find(|p| p.is_file());
    (code, vars)
}

fn image_format(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("qcow2") | Some("qcow") | Some("cow") => "qcow2",
        _ => "raw",
    }
}

/// Options for `apple vm create`.
#[derive(Debug, Clone)]
pub struct AppleVmCreateOpts {
    pub name: String,
    pub image: PathBuf,
    pub opencore: Option<PathBuf>,
    pub ovmf_code: Option<PathBuf>,
    pub ovmf_vars: Option<PathBuf>,
    pub mem: String,
    pub cpus: u32,
    pub disk: String,
    pub dir: Option<PathBuf>,
    pub dry_run: bool,
}

/// `platform-dev apple vm create`
pub fn cmd_vm_create(opts: &AppleVmCreateOpts) -> Result<(), CliError> {
    if !tools::safe_name(&opts.name) {
        return Err(CliError::usage(format!(
            "invalid VM name '{}': use letters, digits, '.', '_' or '-' (no leading dot or dash)",
            opts.name
        )));
    }
    if opts.cpus == 0 {
        return Err(CliError::usage("--cpus must be at least 1"));
    }
    let mem_mb = vm::parse_mem_mb(&opts.mem)?;
    let disk_gb = vm::parse_disk_gb(&opts.disk)?;
    if !opts.image.is_file() {
        return Err(CliError::failed(format!(
            "macOS installer/recovery image not found: {} (provide your own Apple image; nothing is downloaded)",
            opts.image.display()
        )));
    }
    if let Some(oc) = &opts.opencore {
        if !oc.is_file() {
            return Err(CliError::failed(format!("OpenCore image not found: {}", oc.display())));
        }
    }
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
    let args = vm::qemu_img_create_args(&disk, disk_gb, None);
    let (found_code, found_vars) = find_ovmf();
    let code = opts.ovmf_code.clone().or(found_code);
    if let Some(c) = &code {
        if !c.is_file() {
            return Err(CliError::failed(format!("OVMF code file not found: {}", c.display())));
        }
    }
    let vars_template = opts.ovmf_vars.clone().or(found_vars);
    if let Some(v) = &vars_template {
        if !v.is_file() {
            return Err(CliError::failed(format!("OVMF vars file not found: {}", v.display())));
        }
    }
    if opts.dry_run {
        println!("{}", tools::format_command(&qemu_img, &args));
        println!("# would write metadata {}", meta_file.display());
        println!("# note: {APPLE_LICENCE_NOTE}");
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
    // OVMF vars must be writable, so keep a per-VM copy of the template rather than the shared one.
    let vars_for_vm = match &vars_template {
        Some(template) => {
            let dst = dir.join("OVMF_VARS.fd");
            fs::copy(template, &dst)
                .map_err(|e| CliError::failed(format!("copy OVMF vars to {}: {e}", dst.display())))?;
            Some(dst.display().to_string())
        }
        None => None,
    };
    let mut meta = VmMeta::new(&opts.name, "macos", &dir, &disk, mem_mb, opts.cpus, disk_gb);
    meta.display = "vnc".to_string();
    meta.vnc_port = 5901;
    meta.disk_bus = "virtio".to_string();
    meta.installer_image =
        Some(fs::canonicalize(&opts.image).unwrap_or_else(|_| opts.image.clone()).display().to_string());
    meta.opencore =
        opts.opencore.as_ref().map(|p| fs::canonicalize(p).unwrap_or_else(|_| p.clone()).display().to_string());
    meta.ovmf_code = code.map(|p| p.display().to_string());
    meta.ovmf_vars = vars_for_vm;
    vm::save_meta(&dir, &meta)?;
    println!("created macOS VM '{}' in {}", opts.name, dir.display());
    println!("  disk:    {} ({} GiB)", disk.display(), disk_gb);
    println!("  image:   {}", meta.installer_image.as_deref().unwrap_or("-"));
    match &meta.opencore {
        Some(oc) => println!("  opencore: {oc}"),
        None => println!("  opencore: missing (pass --opencore OpenCore.qcow2 or --opencore at run)"),
    }
    match &meta.ovmf_code {
        Some(c) => println!("  ovmf:    code {c}, vars {}", meta.ovmf_vars.as_deref().unwrap_or("missing")),
        None => println!("  ovmf:    not found (install ovmf or pass --ovmf-code/--ovmf-vars)"),
    }
    println!("  meta:    {}", meta_file.display());
    println!("note: {APPLE_LICENCE_NOTE}");
    println!("next: platform-dev apple vm run --name {} --osk <apple-smc-osk> --install", opts.name);
    Ok(())
}

/// Build the full `qemu-system-x86_64` argv for a macOS VM. Pure so tests lock down the layout.
#[allow(clippy::too_many_arguments)]
pub fn build_vm_args(
    meta: &VmMeta,
    osk: &str,
    opencore: &Path,
    ovmf_code: &Path,
    ovmf_vars: &Path,
    install: bool,
    display: &str,
    qmp_sock: &Path,
) -> Vec<String> {
    let mut a: Vec<String> = vec![
        "-name".into(),
        meta.name.clone(),
        "-machine".into(),
        "q35".into(),
        "-accel".into(),
        "kvm".into(),
        "-cpu".into(),
        "Penryn,kvm=on,vendor=GenuineIntel,+invtsc,vmware-cpuid-freq=on".into(),
        "-smp".into(),
        meta.cpus.to_string(),
        "-m".into(),
        meta.mem_mb.to_string(),
        "-device".into(),
        format!("isa-applesmc,osk={osk}"),
        "-drive".into(),
        format!("if=pflash,format=raw,readonly=on,file={}", ovmf_code.display()),
        "-drive".into(),
        format!("if=pflash,format=raw,file={}", ovmf_vars.display()),
        "-drive".into(),
        format!("if=none,id=opencore,format=qcow2,file={}", opencore.display()),
        "-device".into(),
        "ide-hd,bus=ide.0,drive=opencore".into(),
        "-drive".into(),
        format!("file={},if=none,id=disk0,format=qcow2", meta.disk),
        "-device".into(),
        "virtio-blk-pci,drive=disk0".into(),
    ];
    if install {
        if let Some(image) = &meta.installer_image {
            let img = Path::new(image);
            a.extend([
                "-drive".into(),
                format!("file={image},if=none,id=install,format={}", image_format(img)),
                "-device".into(),
                "ide-hd,bus=ide.2,drive=install".into(),
            ]);
        }
    }
    a.extend([
        "-netdev".into(),
        "user,id=net0".into(),
        "-device".into(),
        "virtio-net-pci,netdev=net0".into(),
        "-device".into(),
        "qemu-xhci".into(),
        "-device".into(),
        "usb-tablet".into(),
        "-device".into(),
        "usb-kbd".into(),
    ]);
    match display {
        "vnc" => a.extend([
            "-display".into(),
            "none".into(),
            "-vnc".into(),
            format!("127.0.0.1:{}", meta.vnc_port.saturating_sub(5900)),
        ]),
        "gtk" => a.extend(["-display".into(), "gtk".into()]),
        _ => a.extend(["-display".into(), "none".into()]),
    }
    a.extend(["-qmp".into(), format!("unix:{},server=on,wait=off", qmp_sock.display())]);
    a
}

/// Options for `apple vm run`.
#[derive(Debug, Clone)]
pub struct AppleVmRunOpts {
    pub name: String,
    pub install: bool,
    pub headless: bool,
    pub osk: Option<String>,
    pub opencore: Option<PathBuf>,
    pub dir: Option<PathBuf>,
    pub dry_run: bool,
}

/// `platform-dev apple vm run`
pub fn cmd_vm_run(opts: &AppleVmRunOpts) -> Result<(), CliError> {
    if !tools::safe_name(&opts.name) {
        return Err(CliError::usage(format!("invalid VM name '{}'", opts.name)));
    }
    let dir = resolve_vm_dir(&opts.name, opts.dir.as_deref());
    let meta = vm::load_meta(&dir, &opts.name).map_err(|e| {
        CliError::failed(format!(
            "{} — create it first: platform-dev apple vm create --name {} --image <apple-recovery-image> --opencore <OpenCore.qcow2>",
            e.message, opts.name
        ))
    })?;
    if !Path::new(&meta.disk).is_file() {
        return Err(CliError::failed(format!("VM disk missing: {}", meta.disk)));
    }
    if let Some(pid) = vm::running_pid(&dir) {
        return Err(CliError::failed(format!(
            "VM '{}' is already running (pid {pid}); stop it first: platform-dev apple vm stop --name {}",
            opts.name, opts.name
        )));
    }
    let opencore = match opts
        .opencore
        .clone()
        .or_else(|| meta.opencore.as_ref().map(PathBuf::from))
    {
        Some(p) => p,
        None => {
            return Err(CliError::failed(
                "OpenCore image required: macOS on QEMU boots through OpenCore (e.g. OpenCore.qcow2 from docker-osx/osx-KVM). Pass --opencore PATH to `apple vm create` or `apple vm run`; nothing is downloaded.",
            ))
        }
    };
    if !opencore.is_file() {
        return Err(CliError::failed(format!("OpenCore image not found: {}", opencore.display())));
    }
    let osk = opts.osk.clone().or_else(|| env::var("PLATFORM_DEV_OSK").ok()).unwrap_or_default();
    if osk.trim().is_empty() {
        return Err(CliError::failed(
            "Apple SMC OSK string required: pass --osk or set PLATFORM_DEV_OSK (extract it from your own Apple hardware/docker-osx config; this tool does not ship Apple's OSK)",
        ));
    }
    let (found_code, found_vars) = find_ovmf();
    let ovmf_code = meta
        .ovmf_code
        .as_ref()
        .map(PathBuf::from)
        .or(found_code)
        .ok_or_else(|| {
            CliError::failed(
                "OVMF firmware not found: install ovmf (sudo apt install ovmf) or pass --ovmf-code/--ovmf-vars to `apple vm create`",
            )
        })?;
    if !ovmf_code.is_file() {
        return Err(CliError::failed(format!("OVMF code file not found: {}", ovmf_code.display())));
    }
    let ovmf_vars = match meta.ovmf_vars.as_ref().map(PathBuf::from).filter(|p| p.is_file()) {
        Some(p) => p,
        None => {
            let template = found_vars.ok_or_else(|| {
                CliError::failed(
                    "OVMF vars template not found: install ovmf (sudo apt install ovmf) or pass --ovmf-vars to `apple vm create`",
                )
            })?;
            if opts.dry_run {
                dir.join("OVMF_VARS.fd")
            } else {
                let dst = dir.join("OVMF_VARS.fd");
                fs::copy(&template, &dst)
                    .map_err(|e| CliError::failed(format!("copy OVMF vars to {}: {e}", dst.display())))?;
                dst
            }
        }
    };
    let qemu = tools::which("qemu-system-x86_64")
        .ok_or_else(|| CliError::failed("qemu-system-x86_64 not found: install qemu-system-x86"))?;
    let kvm = tools::kvm_available();
    let display = if opts.headless { "vnc".to_string() } else { meta.display.clone() };
    let qmp = vm::qmp_path(&dir);
    let args = build_vm_args(&meta, osk.trim(), &opencore, &ovmf_code, &ovmf_vars, opts.install, &display, &qmp);
    if opts.dry_run {
        println!("{}", tools::format_command(&qemu, &args));
        println!("# VNC: 127.0.0.1:{}", meta.vnc_port);
        println!("# note: {APPLE_LICENCE_NOTE}");
        if !kvm {
            println!("# note: KVM unavailable (/dev/kvm); macOS cannot practically run under TCG");
        }
        return Ok(());
    }
    if !kvm {
        return Err(CliError::failed(
            "macOS VM needs KVM (/dev/kvm missing or not writable); QEMU TCG cannot practically boot macOS. Add your user to the kvm group or enable VT-x/AMD-V.",
        ));
    }
    let _ = fs::remove_file(&qmp);
    let log = vm::log_path(&dir);
    let pid = vm::spawn_detached(&qemu, &args, &log, &dir)?;
    println!("started macOS VM '{}' (pid {pid})", opts.name);
    println!("  qmp:   {}", qmp.display());
    println!("  log:   {}", log.display());
    if display == "vnc" {
        println!("  vnc:   127.0.0.1:{} (display :{})", meta.vnc_port, meta.vnc_port.saturating_sub(5900));
    }
    println!("  stop:  platform-dev apple vm stop --name {}", opts.name);
    println!("note: {APPLE_LICENCE_NOTE}");
    Ok(())
}

/// `platform-dev apple vm list`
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
        let vms: Vec<serde_json::Value> = rows
            .iter()
            .map(|(m, pid)| {
                let mut v = serde_json::to_value(m).unwrap_or(serde_json::Value::Null);
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("running".to_string(), serde_json::json!(pid.is_some()));
                    obj.insert("pid".to_string(), serde_json::json!(pid));
                }
                v
            })
            .collect();
        let v = serde_json::json!({"root": tools::display_path(&root), "kvm": tools::kvm_available(), "vms": vms});
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return Ok(());
    }
    println!("macOS VM dir: {}", tools::display_path(&root));
    if rows.is_empty() {
        println!("macOS VMs: none (create one: platform-dev apple vm create --name macos --image <apple-image> --opencore <OpenCore.qcow2>)");
        return Ok(());
    }
    println!(
        "{:<16} {:<8} {:<8} {:<7} {:<6} {:>6} {:>4}  OPENCORE",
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
            m.opencore.as_deref().unwrap_or("-")
        );
    }
    Ok(())
}

/// `platform-dev apple vm stop --name N [--force]`
pub fn cmd_vm_stop(name: &str, force: bool, dir: Option<&Path>) -> Result<(), CliError> {
    if !tools::safe_name(name) {
        return Err(CliError::usage(format!("invalid VM name '{name}'")));
    }
    let dir = resolve_vm_dir(name, dir);
    let _meta = vm::load_meta(&dir, name)?;
    match vm::stop_vm(&dir, force, 20)? {
        Some(res) => println!("stopped macOS VM '{name}' (pid {}) via {}", res.pid, res.method),
        None => println!("macOS VM '{name}' is not running"),
    }
    Ok(())
}

/// `platform-dev apple vm screenshot --name N --out FILE`
pub fn cmd_vm_screenshot(name: &str, out: &Path, dir: Option<&Path>) -> Result<(), CliError> {
    if !tools::safe_name(name) {
        return Err(CliError::usage(format!("invalid VM name '{name}'")));
    }
    let dir = resolve_vm_dir(name, dir);
    let _meta = vm::load_meta(&dir, name)?;
    let bytes = vm::screendump(&dir, out)?;
    println!("saved {} ({bytes} bytes) from macOS VM '{name}' via QMP screendump", out.display());
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// osxcross build (`platform-dev apple cross`)
// ---------------------------------------------------------------------------------------------

/// Options for `apple cross`.
#[derive(Debug, Clone)]
pub struct AppleCrossOpts {
    pub dir: Option<PathBuf>,
    pub release: bool,
    pub target: String,
    pub sdk: Option<PathBuf>,
    pub osxcross: Option<PathBuf>,
    pub dry_run: bool,
}

/// Cargo argv for a macOS cross build.
pub fn cross_args(release: bool, target: &str) -> Vec<String> {
    let mut args = vec!["build".to_string(), "--target".to_string(), target.to_string()];
    if release {
        args.push("--release".to_string());
    }
    args
}

/// osxcross clang wrapper name for a Rust macOS target triple.
pub fn clang_wrapper(target: &str) -> Result<&'static str, CliError> {
    match target {
        "x86_64-apple-darwin" => Ok("o64-clang"),
        "aarch64-apple-darwin" => Ok("oa64-clang"),
        other => Err(CliError::usage(format!(
            "unsupported macOS target '{other}' (x86_64-apple-darwin | aarch64-apple-darwin)"
        ))),
    }
}

/// Find the osxcross root: explicit `--osxcross`, `$OSXCROSS_ROOT`, `$OSXCROSS`, or `~/osxcross`.
pub fn find_osxcross(explicit: Option<&Path>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = explicit {
        candidates.push(p.to_path_buf());
    }
    for var in ["OSXCROSS_ROOT", "OSXCROSS"] {
        if let Some(v) = env::var_os(var) {
            if !v.is_empty() {
                candidates.push(PathBuf::from(v));
            }
        }
    }
    candidates.push(tools::home_dir().join("osxcross"));
    candidates.into_iter().find(|p| p.join("bin").is_dir() && p.join("SDK").is_dir())
}

fn newest_sdk(dir: &Path) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    let mut sdks: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("MacOSX") && n.ends_with(".sdk"))
                    .unwrap_or(false)
        })
        .collect();
    sdks.sort();
    sdks.pop()
}

/// Probe osxcross and the SDK; returns (root, wrapper clang, clang++, sdk).
pub fn probe_osxcross(
    explicit_root: Option<&Path>,
    explicit_sdk: Option<&Path>,
    target: &str,
) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf), CliError> {
    let wrapper = clang_wrapper(target)?;
    let root = find_osxcross(explicit_root).ok_or_else(|| {
        CliError::failed(
            "osxcross not found: clone https://github.com/tpoechtrager/osxcross, put an Apple SDK you extracted from Xcode (you supply it; this tool does not redistribute Apple SDKs) in osxcross/tarballs, run ./build.sh, then set OSXCROSS_ROOT or pass --osxcross DIR",
        )
    })?;
    let clang = root.join("bin").join(wrapper);
    let clangxx = root.join("bin").join(format!("{wrapper}++"));
    for (path, name) in [(&clang, wrapper), (&clangxx, "clang++ wrapper")] {
        if !tools::is_executable(path) {
            return Err(CliError::failed(format!(
                "osxcross {name} not found: {} (build osxcross for target {target})",
                path.display()
            )));
        }
    }
    let sdk = match explicit_sdk {
        Some(s) => {
            if !s.is_dir() {
                return Err(CliError::failed(format!("macOS SDK directory not found: {}", s.display())));
            }
            s.to_path_buf()
        }
        None => newest_sdk(&root.join("SDK")).ok_or_else(|| {
            CliError::failed(format!(
                "no MacOSX*.sdk under {}; extract an Apple SDK from your Xcode into osxcross/SDK (or pass --sdk DIR)",
                root.join("SDK").display()
            ))
        })?,
    };
    Ok((root, clang, clangxx, sdk))
}

/// Environment overrides for an osxcross cargo build (pure; unit-tested).
pub fn osxcross_env(root: &Path, clang: &Path, clangxx: &Path, sdk: &Path, target: &str) -> Vec<(String, String)> {
    let underscore = target.replace('-', "_");
    let upper = target.replace('-', "_").to_ascii_uppercase();
    let mut paths: Vec<PathBuf> = vec![root.join("bin")];
    if let Some(existing) = env::var_os("PATH") {
        paths.extend(env::split_paths(&existing));
    }
    let path = match env::join_paths(&paths) {
        Ok(joined) => joined.to_string_lossy().into_owned(),
        Err(_) => root.join("bin").display().to_string(),
    };
    vec![
        ("PATH".to_string(), path),
        ("OSXCROSS_ROOT".to_string(), root.display().to_string()),
        ("SDKROOT".to_string(), sdk.display().to_string()),
        (format!("CC_{underscore}"), clang.display().to_string()),
        (format!("CXX_{underscore}"), clangxx.display().to_string()),
        (format!("CARGO_TARGET_{upper}_LINKER"), clang.display().to_string()),
    ]
}

/// `platform-dev apple cross [--dir DIR] [--release] [--target TRIPLE] [--sdk SDK] [--osxcross DIR]`
pub fn cmd_cross(opts: &AppleCrossOpts) -> Result<(), CliError> {
    let (root, clang, clangxx, sdk) = probe_osxcross(opts.osxcross.as_deref(), opts.sdk.as_deref(), &opts.target)?;
    let dir = match opts.dir.as_deref() {
        Some(d) => d.to_path_buf(),
        None => env::current_dir().map_err(|e| CliError::failed(format!("current directory: {e}")))?,
    };
    if !dir.is_dir() {
        return Err(CliError::failed(format!("project directory not found: {}", dir.display())));
    }
    let args = cross_args(opts.release, &opts.target);
    let envs = osxcross_env(&root, &clang, &clangxx, &sdk, &opts.target);
    if opts.dry_run {
        let mut parts: Vec<String> =
            envs.iter().filter(|(k, _)| k != "PATH").map(|(k, v)| format!("{k}={}", tools::shell_quote(v))).collect();
        parts.push(tools::format_command(Path::new("cargo"), &args));
        println!("{}", parts.join(" "));
        println!("# in {}", dir.display());
        return Ok(());
    }
    let cargo = env::var_os("CARGO")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| tools::which("cargo"))
        .ok_or_else(|| CliError::failed("cargo not found: install Rust (https://rustup.rs)"))?;
    let mut cmd = Command::new(&cargo);
    cmd.args(&args).current_dir(&dir);
    for (k, v) in &envs {
        cmd.env(k, v);
    }
    let status =
        cmd.status().map_err(|e| CliError::failed(format!("cannot run {}: {e}", tools::display_path(&cargo))))?;
    if !status.success() {
        return Err(CliError::failed(format!(
            "cargo build for {} failed ({status}); check `rustup target add {}` and the osxcross SDK",
            opts.target, opts.target
        )));
    }
    let profile = if opts.release { "release" } else { "debug" };
    println!("built: {}/target/{}/{profile}", dir.display(), opts.target);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_name_rules() {
        assert!(validate_project_name("Demo").is_ok());
        assert!(validate_project_name("My_App2").is_ok());
        assert!(validate_project_name("1bad").is_err());
        assert!(validate_project_name("has-dash").is_err());
        assert!(validate_project_name("").is_err());
    }

    #[test]
    fn parses_simctl_devices_json() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"devices":{"com.apple.CoreSimulator.SimRuntime.iOS-17-0":[{"udid":"AAA","name":"iPhone 15","state":"Booted","isAvailable":true},{"udid":"BBB","name":"iPhone SE","state":"Shutdown","isAvailable":false}]}}"#,
        )
        .unwrap();
        let devs = parse_sim_devices(&v);
        assert_eq!(devs.len(), 2);
        assert_eq!(devs[0].runtime, "iOS-17-0");
        assert_eq!(devs[0].name, "iPhone 15");
        assert!(devs[0].available);
        assert_eq!(devs[1].udid, "BBB");
        assert!(!devs[1].available);
    }

    #[test]
    fn scaffold_ios_writes_swift_and_project_files() {
        let dir = std::env::temp_dir().join(format!("platform-dev-apple-unit-{}-ios", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (files, _) = scaffold("ios-swiftui", "Demo", &dir).unwrap();
        assert_eq!(files.len(), 5);
        let pkg = fs::read_to_string(dir.join("Package.swift")).unwrap();
        assert!(pkg.contains(".iOS(.v17)"));
        let yml = fs::read_to_string(dir.join("project.yml")).unwrap();
        assert!(yml.contains("PRODUCT_BUNDLE_IDENTIFIER: com.example.demo"));
        assert!(dir.join("Sources/DemoCore/App.swift").is_file());
        // Second run into the same directory must refuse to overwrite.
        assert!(scaffold("ios-swiftui", "Demo", &dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scaffold_c_writes_makefile_with_tabs() {
        let dir = std::env::temp_dir().join(format!("platform-dev-apple-unit-{}-c", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (_, next) = scaffold("c", "hello", &dir).unwrap();
        let makefile = fs::read_to_string(dir.join("Makefile")).unwrap();
        assert!(makefile.contains("\t$(CC) $(CFLAGS) -o $@ $<"));
        assert!(dir.join("main.c").is_file());
        assert!(next.contains("make && ./hello"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scaffold_rejects_unknown_kind() {
        let dir = std::env::temp_dir().join("platform-dev-apple-unit-kind");
        let err = scaffold("rust-gui", "Demo", &dir).unwrap_err();
        assert_eq!(err.code, tools::EXIT_USAGE);
    }

    #[test]
    fn macos_vm_argv_has_opencore_applesmc_ovmf_penryn() {
        let mut meta = VmMeta::new(
            "macos",
            "macos",
            Path::new("/vms/macos/macos"),
            Path::new("/vms/macos/macos.qcow2"),
            8192,
            4,
            64,
        );
        meta.installer_image = Some("/images/BaseSystem.qcow2".into());
        meta.display = "vnc".into();
        meta.vnc_port = 5901;
        let args = build_vm_args(
            &meta,
            "OSKSTRING",
            Path::new("/opt/OpenCore.qcow2"),
            Path::new("/usr/share/OVMF/OVMF_CODE_4M.fd"),
            Path::new("/vms/macos/OVMF_VARS.fd"),
            true,
            "vnc",
            Path::new("/vms/macos/qmp.sock"),
        );
        let joined = args.join(" ");
        for want in [
            "-name macos",
            "-machine q35",
            "-accel kvm",
            "-cpu Penryn,kvm=on,vendor=GenuineIntel,+invtsc,vmware-cpuid-freq=on",
            "-smp 4 -m 8192",
            "-device isa-applesmc,osk=OSKSTRING",
            "-drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd",
            "-drive if=pflash,format=raw,file=/vms/macos/OVMF_VARS.fd",
            "-drive if=none,id=opencore,format=qcow2,file=/opt/OpenCore.qcow2",
            "-device ide-hd,bus=ide.0,drive=opencore",
            "-device virtio-blk-pci,drive=disk0",
            "file=/images/BaseSystem.qcow2,if=none,id=install,format=qcow2",
            "-device ide-hd,bus=ide.2,drive=install",
            "-netdev user,id=net0",
            "-device virtio-net-pci,netdev=net0",
            "-display none -vnc 127.0.0.1:1",
            "-qmp unix:/vms/macos/qmp.sock,server=on,wait=off",
        ] {
            assert!(joined.contains(want), "missing `{want}` in:\n{joined}");
        }
        let no_install = build_vm_args(
            &meta,
            "OSKSTRING",
            Path::new("/opt/OpenCore.qcow2"),
            Path::new("/usr/share/OVMF/OVMF_CODE_4M.fd"),
            Path::new("/vms/macos/OVMF_VARS.fd"),
            false,
            "vnc",
            Path::new("/vms/macos/qmp.sock"),
        )
        .join(" ");
        assert!(!no_install.contains("id=install"));
        assert_eq!(image_format(Path::new("/x/BaseSystem.img")), "raw");
        assert_eq!(image_format(Path::new("/x/BaseSystem.qcow2")), "qcow2");
    }

    #[test]
    fn apple_cross_args_and_wrappers() {
        assert_eq!(cross_args(false, "x86_64-apple-darwin"), vec!["build", "--target", "x86_64-apple-darwin"]);
        assert_eq!(
            cross_args(true, "aarch64-apple-darwin"),
            vec!["build", "--target", "aarch64-apple-darwin", "--release"]
        );
        assert_eq!(clang_wrapper("x86_64-apple-darwin").unwrap(), "o64-clang");
        assert_eq!(clang_wrapper("aarch64-apple-darwin").unwrap(), "oa64-clang");
        assert_eq!(clang_wrapper("riscv64-unknown-linux-gnu").unwrap_err().code, tools::EXIT_USAGE);
        let envs = osxcross_env(
            Path::new("/opt/osxcross"),
            Path::new("/opt/osxcross/bin/o64-clang"),
            Path::new("/opt/osxcross/bin/o64-clang++"),
            Path::new("/opt/osxcross/SDK/MacOSX14.5.sdk"),
            "x86_64-apple-darwin",
        );
        let map: std::collections::BTreeMap<&str, &str> = envs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(map["CC_x86_64_apple_darwin"], "/opt/osxcross/bin/o64-clang");
        assert_eq!(map["CXX_x86_64_apple_darwin"], "/opt/osxcross/bin/o64-clang++");
        assert_eq!(map["CARGO_TARGET_X86_64_APPLE_DARWIN_LINKER"], "/opt/osxcross/bin/o64-clang");
        assert_eq!(map["SDKROOT"], "/opt/osxcross/SDK/MacOSX14.5.sdk");
        // Normalize separators so the assertion holds on Windows too (no-op on unix).
        let sep = if cfg!(windows) { ';' } else { ':' };
        assert!(map["PATH"].replace('\\', "/").starts_with(&format!("/opt/osxcross/bin{sep}")));
    }
}
