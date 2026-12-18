//! Apple platforms: Xcode / iOS Simulator on macOS (`xcrun simctl`), honest host checks on
//! Linux/Windows, and SwiftUI/C project scaffolding that works on any host.
//!
//! There is no way to run Xcode or the iOS Simulator on Linux: Apple's toolchain and SDKs are
//! macOS-only, and QEMU cannot legally or practically emulate macOS/iOS on non-Apple hardware.
//! Commands that need macOS return exit code 3 with that reason.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tools::{self, CliError};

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
}
