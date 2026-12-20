//! Phone: use a real Android phone from the desktop.
//!
//! Resolves `adb` (Android SDK `platform-tools`, `~/.local/opt/scrcpy`, then PATH) and
//! `scrcpy` 2+ (`~/.local/opt/scrcpy`, then PATH), picks the phone over a headset/wireless
//! device, launches an app, sets up `adb reverse tcp:9120 tcp:9120` for a USB gateway fallback
//! and mirrors with scrcpy. Every tool call is fixed argv through `std::process::Command`.

use std::env;
use std::path::{Path, PathBuf};

use crate::android::{self, Device, InstallOpts, LogcatOpts, Sdk, ShotOpts};
use crate::tools::{self, CliError};

/// Default Android package started by `phone launch`.
pub const DEFAULT_APP: &str = "ai.lobotomy.mobile";
/// Default scrcpy window title.
pub const DEFAULT_WINDOW_TITLE: &str = "Lobotomy Labs Agent (Android)";
/// Default `scrcpy --max-size`.
pub const DEFAULT_MAX_SIZE: u32 = 1024;
/// Default host port reversed to the phone for the Lobotomy Labs gateway.
pub const DEFAULT_GATEWAY_PORT: u16 = 9120;

/// Options for `phone launch`.
#[derive(Debug, Clone)]
pub struct LaunchOpts {
    pub app: String,
    pub serial: Option<String>,
    pub max_size: u32,
    pub window_title: String,
    pub no_mirror: bool,
    pub no_reverse: bool,
    pub gateway_port: u16,
    pub dry_run: bool,
    pub extra: Vec<String>,
}

/// Options for `phone mirror`.
#[derive(Debug, Clone)]
pub struct MirrorOpts {
    pub serial: Option<String>,
    pub max_size: u32,
    pub window_title: String,
    pub dry_run: bool,
    pub extra: Vec<String>,
}

/// Options for `phone reverse`.
#[derive(Debug, Clone)]
pub struct ReverseOpts {
    pub port: u16,
    pub serial: Option<String>,
    pub remove: bool,
    pub list: bool,
}

/// Options for `phone logcat`.
#[derive(Debug, Clone)]
pub struct PhoneLogcatOpts {
    pub serial: Option<String>,
    pub lines: u64,
    pub tag: Option<String>,
    pub follow: bool,
    pub clear: bool,
}

fn require_adb(sdk: &Sdk) -> Result<PathBuf, CliError> {
    sdk.adb().ok_or_else(|| {
        CliError::failed(
            "adb not found (looked in the Android SDK platform-tools, ~/.local/opt/scrcpy/adb and on PATH); install platform-tools or the scrcpy 2+ build",
        )
    })
}

/// Resolve the scrcpy binary: `$PLATFORM_DEV_SCRCPY`, `~/.local/opt/scrcpy/scrcpy`, then PATH.
pub fn resolve_scrcpy() -> Result<PathBuf, CliError> {
    if let Some(v) = env::var_os("PLATFORM_DEV_SCRCPY") {
        let p = PathBuf::from(v);
        if tools::is_executable(&p) {
            return Ok(p);
        }
    }
    let local = tools::home_dir().join(".local/opt/scrcpy/scrcpy");
    if tools::is_executable(&local) {
        return Ok(local);
    }
    tools::which("scrcpy").ok_or_else(|| {
        CliError::failed(
            "scrcpy not found (looked in ~/.local/opt/scrcpy and on PATH); install scrcpy 2+ (apt 1.25 fails on Android 17) or use `platform-dev phone screenshot`",
        )
    })
}

/// Parse the version from `scrcpy --version` ("scrcpy 5.1 <https://...>").
pub fn parse_scrcpy_version(text: &str) -> Option<(u32, u32)> {
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let (Some(head), Some(ver)) = (it.next(), it.next()) else {
            continue;
        };
        if head != "scrcpy" {
            continue;
        }
        let mut parts = ver.trim_start_matches('v').split('.');
        let major = parts.next()?.parse::<u32>().ok()?;
        let minor = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
        return Some((major, minor));
    }
    None
}

/// Run `scrcpy --version` and return its parsed version.
pub fn scrcpy_version(path: &Path) -> Option<(u32, u32)> {
    let out = tools::run_capture(path, &["--version"]).ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    parse_scrcpy_version(&text)
}

/// Warn on stderr when scrcpy is older than 2.x (apt 1.25 fails on Android 17 with
/// `NoSuchMethodException ... SurfaceControl.createDisplay`).
pub fn warn_if_old_scrcpy(path: &Path) {
    if let Some((major, minor)) = scrcpy_version(path) {
        if major < 2 {
            eprintln!(
                "platform-dev: warning: scrcpy {major}.{minor} is older than 2.x and fails on Android 17 (SurfaceControl.createDisplay); use scrcpy 5.x in ~/.local/opt/scrcpy"
            );
        }
    }
}

/// Read devices via `adb devices -l`.
pub fn adb_devices(adb: &Path) -> Result<Vec<Device>, CliError> {
    let out = tools::run_capture(adb, &["devices", "-l"])?;
    if !out.status.success() {
        return Err(CliError::failed(format!("adb devices failed: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    Ok(android::parse_devices(&String::from_utf8_lossy(&out.stdout)))
}

/// Score a device for default selection: usable phones over headsets, USB over network/emulator.
pub fn device_score(d: &Device) -> i32 {
    let mut score = 0;
    if d.state != "device" {
        score -= 100;
    }
    if d.serial.contains(':') {
        score -= 5;
    }
    if d.serial.starts_with("emulator-") {
        score -= 10;
    }
    let label = format!(
        "{} {} {}",
        d.model.as_deref().unwrap_or(""),
        d.product.as_deref().unwrap_or(""),
        d.device.as_deref().unwrap_or("")
    )
    .to_ascii_lowercase();
    for headset in ["quest", "oculus", "vr"] {
        if label.contains(headset) {
            score -= 2;
            break;
        }
    }
    score
}

/// Pick the requested serial or the best usable phone (stable on ties).
pub fn pick_device(devices: &[Device], serial: Option<&str>) -> Option<Device> {
    if let Some(s) = serial.filter(|s| !s.is_empty()) {
        return devices.iter().find(|d| d.serial == s).cloned();
    }
    devices.iter().filter(|d| d.state == "device").max_by_key(|d| device_score(d)).cloned()
}

/// Resolve the device serial for a command: explicit `--serial`, else the best usable phone.
fn default_serial(adb: &Path, explicit: Option<&str>) -> Result<String, CliError> {
    if let Some(s) = explicit.filter(|s| !s.is_empty()) {
        return Ok(s.to_string());
    }
    let devices = adb_devices(adb)?;
    pick_device(&devices, None).map(|d| d.serial).ok_or_else(|| {
        CliError::failed(
            "no usable phone attached (state must be `device`); plug in USB and allow debugging, or pair wireless: `platform-dev phone wireless-pair <ip:port> <code>`",
        )
    })
}

/// scrcpy argv for mirroring one phone.
pub fn mirror_args(serial: &str, max_size: u32, window_title: &str, extra: &[String]) -> Vec<String> {
    let mut args = vec![
        "-s".to_string(),
        serial.to_string(),
        "--window-title".to_string(),
        window_title.to_string(),
        "--max-size".to_string(),
        max_size.to_string(),
    ];
    args.extend(extra.iter().cloned());
    args
}

/// adb argv that starts an app through the launcher category.
pub fn launch_monkey_args(serial: &str, app: &str) -> Vec<String> {
    vec![
        "-s".to_string(),
        serial.to_string(),
        "shell".to_string(),
        "monkey".to_string(),
        "-p".to_string(),
        app.to_string(),
        "-c".to_string(),
        "android.intent.category.LAUNCHER".to_string(),
        "1".to_string(),
    ]
}

/// adb argv that starts the Lobotomy Labs NativeActivity directly (fallback when monkey finds no launcher).
pub fn launch_activity_args(serial: &str, app: &str) -> Vec<String> {
    vec![
        "-s".to_string(),
        serial.to_string(),
        "shell".to_string(),
        "am".to_string(),
        "start".to_string(),
        "-n".to_string(),
        format!("{app}/android.app.NativeActivity"),
    ]
}

/// adb argv for `adb reverse tcp:PORT tcp:PORT`.
pub fn reverse_args(serial: &str, port: u16) -> Vec<String> {
    vec!["-s".to_string(), serial.to_string(), "reverse".to_string(), format!("tcp:{port}"), format!("tcp:{port}")]
}

fn reverse_extra_args(serial: &str, tail: &[&str]) -> Vec<String> {
    let mut args = vec!["-s".to_string(), serial.to_string(), "reverse".to_string()];
    args.extend(tail.iter().map(|s| s.to_string()));
    args
}

/// `platform-dev phone devices`
pub fn cmd_devices(sdk: &Sdk, json: bool) -> Result<(), CliError> {
    let adb = require_adb(sdk)?;
    let devices = adb_devices(&adb)?;
    let default = pick_device(&devices, None).map(|d| d.serial);
    if json {
        let v = serde_json::json!({
            "adb": tools::display_path(&adb),
            "devices": devices,
            "default": default,
        });
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return Ok(());
    }
    if devices.is_empty() {
        println!("no phones attached (enable USB debugging or Wireless debugging, or start an emulator)");
        return Ok(());
    }
    println!("{:<24} {:<14} {:<24} DEFAULT", "SERIAL", "STATE", "MODEL");
    for d in &devices {
        let mark = if default.as_deref() == Some(d.serial.as_str()) { "*" } else { "" };
        println!("{:<24} {:<14} {:<24} {}", d.serial, d.state, d.model.as_deref().unwrap_or("-"), mark);
    }
    Ok(())
}

/// `platform-dev phone launch`
pub fn cmd_launch(sdk: &Sdk, opts: &LaunchOpts) -> Result<(), CliError> {
    let adb = require_adb(sdk)?;
    let serial = default_serial(&adb, opts.serial.as_deref())?;
    if !opts.no_reverse {
        let args = reverse_args(&serial, opts.gateway_port);
        if opts.dry_run {
            println!("{}", tools::format_command(&adb, &args));
        } else {
            match tools::run_capture(&adb, &tools::as_strs(&args)) {
                Ok(out) if out.status.success() => {
                    println!("reverse: tcp:{} -> host tcp:{} on {serial}", opts.gateway_port, opts.gateway_port);
                }
                Ok(out) => eprintln!(
                    "platform-dev: warning: adb reverse tcp:{} failed: {}",
                    opts.gateway_port,
                    String::from_utf8_lossy(&out.stderr).trim()
                ),
                Err(e) => eprintln!("platform-dev: warning: adb reverse failed: {}", e.message),
            }
        }
    }
    let monkey = launch_monkey_args(&serial, &opts.app);
    if opts.dry_run {
        println!("{}", tools::format_command(&adb, &monkey));
        if !opts.no_mirror {
            let scrcpy = resolve_scrcpy()?;
            let args = mirror_args(&serial, opts.max_size, &opts.window_title, &opts.extra);
            println!("{}", tools::format_command(&scrcpy, &args));
        }
        return Ok(());
    }
    let out = tools::run_capture(&adb, &tools::as_strs(&monkey))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let started = out.status.success() && !stdout.contains("No activities found") && !stdout.contains("Error:");
    if !started {
        let fallback = launch_activity_args(&serial, &opts.app);
        let fb = tools::run_capture(&adb, &tools::as_strs(&fallback))?;
        if !fb.status.success() || String::from_utf8_lossy(&fb.stderr).to_ascii_lowercase().contains("error") {
            let detail = String::from_utf8_lossy(&fb.stderr).trim().to_string();
            return Err(CliError::failed(format!(
                "could not start {} on {serial}: {}",
                opts.app,
                if detail.is_empty() { stdout.trim().to_string() } else { detail }
            )));
        }
    }
    println!("started {} on {serial}", opts.app);
    if opts.no_mirror {
        return Ok(());
    }
    let scrcpy = resolve_scrcpy()?;
    warn_if_old_scrcpy(&scrcpy);
    let args = mirror_args(&serial, opts.max_size, &opts.window_title, &opts.extra);
    let status = tools::run_inherit(&scrcpy, &args)?;
    if !status.success() {
        return Err(CliError::failed(format!("scrcpy exited with {status}")));
    }
    Ok(())
}

/// `platform-dev phone mirror`
pub fn cmd_mirror(sdk: &Sdk, opts: &MirrorOpts) -> Result<(), CliError> {
    let serial = match opts.serial.as_deref().filter(|s| !s.is_empty()) {
        Some(s) => s.to_string(),
        None => {
            let adb = require_adb(sdk)?;
            default_serial(&adb, None)?
        }
    };
    let scrcpy = resolve_scrcpy()?;
    warn_if_old_scrcpy(&scrcpy);
    let args = mirror_args(&serial, opts.max_size, &opts.window_title, &opts.extra);
    if opts.dry_run {
        println!("{}", tools::format_command(&scrcpy, &args));
        return Ok(());
    }
    let status = tools::run_inherit(&scrcpy, &args)?;
    if !status.success() {
        return Err(CliError::failed(format!("scrcpy exited with {status}")));
    }
    Ok(())
}

/// `platform-dev phone reverse`
pub fn cmd_reverse(sdk: &Sdk, opts: &ReverseOpts) -> Result<(), CliError> {
    let adb = require_adb(sdk)?;
    let serial = default_serial(&adb, opts.serial.as_deref())?;
    if opts.list {
        let args = reverse_extra_args(&serial, &["--list"]);
        let out = tools::run_capture(&adb, &tools::as_strs(&args))?;
        if !out.status.success() {
            return Err(CliError::failed(format!(
                "adb reverse --list failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        print!("{}", String::from_utf8_lossy(&out.stdout));
        return Ok(());
    }
    let args = if opts.remove {
        reverse_extra_args(&serial, &["--remove", &format!("tcp:{}", opts.port)])
    } else {
        reverse_args(&serial, opts.port)
    };
    let out = tools::run_capture(&adb, &tools::as_strs(&args))?;
    if !out.status.success() {
        return Err(CliError::failed(format!("adb reverse failed: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    if opts.remove {
        println!("removed reverse tcp:{} on {serial}", opts.port);
    } else {
        println!("reverse: phone tcp:{} -> host tcp:{} on {serial}", opts.port, opts.port);
    }
    Ok(())
}

/// `platform-dev phone screenshot`
pub fn cmd_screenshot(sdk: &Sdk, out: &Path, serial: Option<&str>) -> Result<(), CliError> {
    let adb = require_adb(sdk)?;
    let serial = default_serial(&adb, serial)?;
    android::cmd_shot(sdk, &ShotOpts { out: out.to_path_buf(), serial: Some(serial) })
}

/// `platform-dev phone logcat`
pub fn cmd_logcat(sdk: &Sdk, opts: &PhoneLogcatOpts) -> Result<(), CliError> {
    let adb = require_adb(sdk)?;
    let serial = default_serial(&adb, opts.serial.as_deref())?;
    android::cmd_logcat(
        sdk,
        &LogcatOpts {
            serial: Some(serial),
            lines: opts.lines,
            tag: opts.tag.clone(),
            follow: opts.follow,
            clear: opts.clear,
        },
    )
}

/// `platform-dev phone install-apk`
pub fn cmd_install_apk(sdk: &Sdk, apk: &Path, serial: Option<&str>, reinstall: bool) -> Result<(), CliError> {
    let adb = require_adb(sdk)?;
    let serial = default_serial(&adb, serial)?;
    android::cmd_install(sdk, &InstallOpts { apk: apk.to_path_buf(), serial: Some(serial), reinstall })
}

/// `platform-dev phone wireless-pair`
pub fn cmd_wireless_pair(sdk: &Sdk, address: &str, code: &str, connect: Option<&str>) -> Result<(), CliError> {
    let adb = require_adb(sdk)?;
    let out = tools::run_capture(&adb, &["pair", address, code])?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !stdout.trim().is_empty() {
        print!("{stdout}");
    }
    if !stderr.trim().is_empty() {
        eprint!("{stderr}");
    }
    if !out.status.success() || stdout.contains("Failed") {
        return Err(CliError::failed(format!(
            "adb pair {address} failed: {}",
            if stderr.trim().is_empty() { stdout.trim() } else { stderr.trim() }
        )));
    }
    if let Some(addr) = connect.filter(|c| !c.is_empty()) {
        let out = tools::run_capture(&adb, &["connect", addr])?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        if !stdout.trim().is_empty() {
            print!("{stdout}");
        }
        if !stderr.trim().is_empty() {
            eprint!("{stderr}");
        }
        if !out.status.success() || stdout.contains("unable to connect") || stdout.contains("failed to connect") {
            return Err(CliError::failed(format!(
                "adb connect {addr} failed: {}",
                if stderr.trim().is_empty() { stdout.trim() } else { stderr.trim() }
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(serial: &str, state: &str, model: Option<&str>) -> Device {
        Device {
            serial: serial.to_string(),
            state: state.to_string(),
            model: model.map(str::to_string),
            product: None,
            device: None,
            transport_id: None,
        }
    }

    #[test]
    fn parses_scrcpy_version_lines() {
        assert_eq!(parse_scrcpy_version("scrcpy 5.1 <https://github.com/Genymobile/scrcpy>\n"), Some((5, 1)));
        assert_eq!(parse_scrcpy_version("scrcpy 1.25\n"), Some((1, 25)));
        assert_eq!(parse_scrcpy_version("Dependencies (compiled / linked):\n"), None);
        assert_eq!(parse_scrcpy_version(""), None);
    }

    #[test]
    fn picks_phone_over_headset_and_usb_over_wireless() {
        let devices = vec![
            dev("340YC20G9L0FH5", "device", Some("Quest_3S")),
            dev("192.0.2.10:5555", "device", Some("SM_S938W")),
            dev("R5CY425BGGX", "device", Some("SM_S938W")),
            dev("emulator-5554", "device", Some("sdk_gphone64_x86_64")),
            dev("R58M12345AB", "unauthorized", None),
        ];
        let picked = pick_device(&devices, None).unwrap();
        assert_eq!(picked.serial, "R5CY425BGGX");
        assert_eq!(pick_device(&devices, Some("340YC20G9L0FH5")).unwrap().serial, "340YC20G9L0FH5");
        assert!(pick_device(&devices, Some("missing")).is_none());
    }

    #[test]
    fn mirror_args_include_title_and_extra() {
        let args = mirror_args("R5CY", 1024, "Lobotomy Labs Agent (Android)", &["--turn-screen-off".to_string()]);
        assert_eq!(
            args,
            vec!["-s", "R5CY", "--window-title", "Lobotomy Labs Agent (Android)", "--max-size", "1024", "--turn-screen-off"]
        );
    }

    #[test]
    fn launch_and_reverse_args_are_fixed_argv() {
        assert_eq!(
            launch_monkey_args("R5CY", DEFAULT_APP),
            vec![
                "-s",
                "R5CY",
                "shell",
                "monkey",
                "-p",
                "ai.lobotomy.mobile",
                "-c",
                "android.intent.category.LAUNCHER",
                "1"
            ]
        );
        assert_eq!(
            launch_activity_args("R5CY", DEFAULT_APP),
            vec!["-s", "R5CY", "shell", "am", "start", "-n", "ai.lobotomy.mobile/android.app.NativeActivity"]
        );
        assert_eq!(reverse_args("R5CY", DEFAULT_GATEWAY_PORT), vec!["-s", "R5CY", "reverse", "tcp:9120", "tcp:9120"]);
    }
}
