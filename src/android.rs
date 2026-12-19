//! Android: SDK discovery, AVDs, emulator boot, adb (devices, install, logcat, screenshots, shell),
//! NDK cross-compile environment, Gradle wrapper runs and scrcpy.
//!
//! All device and emulator work is argv-only through `std::process::Command`; screenshots are
//! written straight from `adb exec-out screencap -p` stdout to a file (binary safe).

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::tools::{self, CliError};

/// Milliseconds between boot polls (`adb shell getprop sys.boot_completed`).
const BOOT_POLL_MS: u64 = 250;
const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Resolved Android SDK root and tool paths.
#[derive(Debug, Clone)]
pub struct Sdk {
    pub root: PathBuf,
}

impl Sdk {
    /// Resolve the SDK root: explicit `--sdk`, then `$PLATFORM_DEV_ANDROID_SDK`, `$ANDROID_HOME`,
    /// `$ANDROID_SDK_ROOT`, then `~/Android/Sdk`.
    pub fn resolve(explicit: Option<&Path>, home: &Path) -> Sdk {
        if let Some(p) = explicit {
            return Sdk { root: p.to_path_buf() };
        }
        for var in ["PLATFORM_DEV_ANDROID_SDK", "ANDROID_HOME", "ANDROID_SDK_ROOT"] {
            if let Some(v) = env::var_os(var) {
                if !v.is_empty() {
                    return Sdk { root: PathBuf::from(v) };
                }
            }
        }
        Sdk { root: home.join("Android/Sdk") }
    }

    /// Construct from a known root (used by tests).
    pub fn with_root(root: impl Into<PathBuf>) -> Sdk {
        Sdk { root: root.into() }
    }

    /// `$SDK/platform-tools/adb`, then `~/.local/opt/scrcpy/adb`, else `adb` on PATH.
    pub fn adb(&self) -> Option<PathBuf> {
        let local = tools::home_dir().join(".local/opt/scrcpy/adb");
        tools::first_existing(&[self.root.join("platform-tools/adb"), local], "adb")
    }

    /// `$SDK/emulator/emulator`, else `emulator` on PATH.
    pub fn emulator(&self) -> Option<PathBuf> {
        tools::first_existing(&[self.root.join("emulator/emulator")], "emulator")
    }

    /// `$SDK/cmdline-tools/latest/bin/<name>`, then other cmdline-tools versions, legacy
    /// `$SDK/tools/bin/<name>`, then `PATH`.
    fn cmdline_tool(&self, name: &str) -> Option<PathBuf> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        candidates.push(self.root.join("cmdline-tools/latest/bin").join(name));
        if let Ok(rd) = fs::read_dir(self.root.join("cmdline-tools")) {
            let mut listed: Vec<PathBuf> =
                rd.flatten().map(|e| e.path().join("bin").join(name)).filter(|p| p.is_file()).collect();
            listed.sort();
            candidates.extend(listed);
        }
        candidates.push(self.root.join("tools/bin").join(name));
        tools::first_existing(&candidates, name)
    }

    /// `avdmanager` from cmdline-tools or PATH.
    pub fn avdmanager(&self) -> Option<PathBuf> {
        self.cmdline_tool("avdmanager")
    }

    /// `sdkmanager` from cmdline-tools or PATH.
    pub fn sdkmanager(&self) -> Option<PathBuf> {
        self.cmdline_tool("sdkmanager")
    }

    /// Newest NDK under `$SDK/ndk`.
    pub fn ndk(&self) -> Option<PathBuf> {
        newest_dir(&self.root.join("ndk"))
    }

    /// Newest build-tools version directory name under `$SDK/build-tools`.
    pub fn build_tools(&self) -> Option<String> {
        let mut names: Vec<String> = read_dir_names(&self.root.join("build-tools"));
        names.sort_by_key(|v| version_key(v));
        names.pop()
    }

    /// Platform directory names under `$SDK/platforms` (for example `android-33`).
    pub fn platforms(&self) -> Vec<String> {
        let mut names = read_dir_names(&self.root.join("platforms"));
        names.sort();
        names
    }

    /// System image tuples under `$SDK/system-images` as `api;tag;abi`.
    pub fn system_images(&self) -> Vec<String> {
        let mut out = Vec::new();
        for api in read_dir_names(&self.root.join("system-images")) {
            for tag in read_dir_names(&self.root.join("system-images").join(&api)) {
                for abi in read_dir_names(&self.root.join("system-images").join(&api).join(&tag)) {
                    out.push(format!("{api};{tag};{abi}"));
                }
            }
        }
        out.sort();
        out
    }

    /// `scrcpy` in `~/.local/opt/scrcpy` (2+ shipped build), else `scrcpy` on PATH.
    pub fn scrcpy(&self) -> Option<PathBuf> {
        let local = tools::home_dir().join(".local/opt/scrcpy/scrcpy");
        tools::first_existing(&[local], "scrcpy")
    }

    /// Inventory for `doctor --json`.
    pub fn info(&self) -> AndroidInfo {
        let avds = list_avds(self);
        AndroidInfo {
            sdk: tools::display_path(&self.root),
            sdk_exists: self.root.is_dir(),
            adb: self.adb().map(|p| tools::display_path(&p)),
            emulator: self.emulator().map(|p| tools::display_path(&p)),
            avdmanager: self.avdmanager().map(|p| tools::display_path(&p)),
            sdkmanager: self.sdkmanager().map(|p| tools::display_path(&p)),
            ndk: self.ndk().map(|p| tools::display_path(&p)),
            latest_build_tools: self.build_tools(),
            platforms: self.platforms(),
            system_images: self.system_images(),
            scrcpy: self.scrcpy().map(|p| tools::display_path(&p)),
            avds: avds.avds,
            avds_source: avds.source,
        }
    }
}

/// Serializable Android inventory (doctor output).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AndroidInfo {
    pub sdk: String,
    pub sdk_exists: bool,
    pub adb: Option<String>,
    pub emulator: Option<String>,
    pub avdmanager: Option<String>,
    pub sdkmanager: Option<String>,
    pub ndk: Option<String>,
    pub latest_build_tools: Option<String>,
    pub platforms: Vec<String>,
    pub system_images: Vec<String>,
    pub scrcpy: Option<String>,
    pub avds: Vec<String>,
    pub avds_source: String,
}

fn read_dir_names(dir: &Path) -> Vec<String> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect()
}

fn newest_dir(parent: &Path) -> Option<PathBuf> {
    let mut names = read_dir_names(parent);
    if names.is_empty() {
        return None;
    }
    names.sort_by_key(|v| version_key(v));
    names.pop().map(|n| parent.join(n))
}

/// Compare dotted version strings numerically (`27.0.12077973` > `23.1.7779620`).
fn version_key(v: &str) -> Vec<u64> {
    v.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect()
}

fn require_adb(sdk: &Sdk) -> Result<PathBuf, CliError> {
    sdk.adb().ok_or_else(|| {
        CliError::failed(format!(
            "adb not found (looked in {}/platform-tools/adb and on PATH); install platform-tools: sdkmanager 'platform-tools'",
            tools::display_path(&sdk.root)
        ))
    })
}

fn require_emulator(sdk: &Sdk) -> Result<PathBuf, CliError> {
    sdk.emulator().ok_or_else(|| {
        CliError::failed(format!(
            "Android emulator not found (looked in {}/emulator/emulator and on PATH); install it: sdkmanager emulator",
            tools::display_path(&sdk.root)
        ))
    })
}

/// Result of enumerating AVDs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvdList {
    pub avds: Vec<String>,
    pub source: String,
}

/// Parse `emulator -list-avds` output: one AVD name per line, ignoring blank and `#` lines.
pub fn parse_avds(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('-'))
        .map(str::to_string)
        .collect()
}

/// List AVDs with `emulator -list-avds`; when the emulator binary is missing, fall back to
/// `~/.android/avd/*.ini`.
pub fn list_avds(sdk: &Sdk) -> AvdList {
    if let Some(em) = sdk.emulator() {
        if let Ok(out) = tools::run_capture(&em, &["-list-avds"]) {
            if out.status.success() {
                let avds = parse_avds(&String::from_utf8_lossy(&out.stdout));
                return AvdList { avds, source: "emulator".to_string() };
            }
        }
    }
    let dir = tools::home_dir().join(".android/avd");
    let mut avds: Vec<String> = fs::read_dir(&dir)
        .ok()
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().into_string().ok()?;
                    name.strip_suffix(".ini").map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    avds.sort();
    AvdList { avds, source: "avd-dir".to_string() }
}

/// One `adb devices -l` row.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Device {
    pub serial: String,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transport_id: Option<String>,
}

/// Parse `adb devices -l` output.
pub fn parse_devices(text: &str) -> Vec<Device> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("List of devices") || line.starts_with('*') {
            continue;
        }
        let mut it = line.split_whitespace();
        let (Some(serial), Some(state)) = (it.next(), it.next()) else {
            continue;
        };
        let mut dev = Device {
            serial: serial.to_string(),
            state: state.to_string(),
            model: None,
            product: None,
            device: None,
            transport_id: None,
        };
        for kv in it {
            if let Some((k, v)) = kv.split_once(':') {
                let v = v.to_string();
                match k {
                    "model" => dev.model = Some(v),
                    "product" => dev.product = Some(v),
                    "device" => dev.device = Some(v),
                    "transport_id" => dev.transport_id = Some(v),
                    _ => {}
                }
            }
        }
        out.push(dev);
    }
    out
}

/// `platform-dev android list-avds`
pub fn cmd_list_avds(sdk: &Sdk, json: bool) -> Result<(), CliError> {
    let list = list_avds(sdk);
    if json {
        let v = serde_json::json!({
            "sdk": tools::display_path(&sdk.root),
            "source": list.source,
            "avds": list.avds,
        });
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return Ok(());
    }
    if list.avds.is_empty() {
        println!("no AVDs found (source: {})", list.source);
        println!(
            "create one: avdmanager create avd -n pixel -k 'system-images;android-33;google_apis;x86_64' -d pixel_6"
        );
    } else {
        for avd in &list.avds {
            println!("{avd}");
        }
    }
    Ok(())
}

/// `platform-dev android devices`
pub fn cmd_devices(sdk: &Sdk, json: bool) -> Result<(), CliError> {
    let adb = require_adb(sdk)?;
    let out = tools::run_capture(&adb, &["devices", "-l"])?;
    if !out.status.success() {
        return Err(CliError::failed(format!("adb devices failed: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    let devices = parse_devices(&String::from_utf8_lossy(&out.stdout));
    if json {
        let v = serde_json::json!({
            "adb": tools::display_path(&adb),
            "devices": devices,
        });
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return Ok(());
    }
    if devices.is_empty() {
        println!("no devices attached (start an emulator with `platform-dev android boot <avd>` or plug in a phone)");
        return Ok(());
    }
    println!("{:<24} {:<14} MODEL", "SERIAL", "STATE");
    for d in &devices {
        println!("{:<24} {:<14} {}", d.serial, d.state, d.model.as_deref().unwrap_or("-"));
    }
    Ok(())
}

/// Options for `android boot`.
#[derive(Debug, Clone)]
pub struct BootOpts {
    pub avd: String,
    pub headless: bool,
    pub cold: bool,
    pub port: u16,
    pub wait_secs: u64,
    pub gpu: Option<String>,
    pub dry_run: bool,
}

/// Build emulator argv for [`BootOpts`].
pub fn boot_args(opts: &BootOpts) -> Vec<String> {
    let mut args = vec!["-avd".to_string(), opts.avd.clone(), "-port".to_string(), opts.port.to_string()];
    if opts.cold {
        args.push("-no-snapshot".to_string());
    } else {
        args.push("-no-snapshot-save".to_string());
    }
    if opts.headless {
        args.push("-no-window".to_string());
    }
    let gpu = opts.gpu.clone().unwrap_or_else(|| {
        if opts.headless {
            "swiftshader_indirect".to_string()
        } else {
            "auto".to_string()
        }
    });
    args.push("-gpu".to_string());
    args.push(gpu);
    args
}

fn boot_completed(adb: &Path, serial: &str) -> bool {
    match tools::run_capture(adb, &["-s", serial, "shell", "getprop", "sys.boot_completed"]) {
        Ok(out) => out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "1",
        Err(_) => false,
    }
}

/// `platform-dev android boot <avd>`
pub fn cmd_boot(sdk: &Sdk, opts: &BootOpts) -> Result<(), CliError> {
    let emulator = require_emulator(sdk)?;
    let avds = list_avds(sdk);
    if !avds.avds.is_empty() && !avds.avds.iter().any(|a| a == &opts.avd) {
        return Err(CliError::usage(format!("AVD '{}' not found (available: {})", opts.avd, avds.avds.join(", "))));
    }
    if avds.avds.is_empty() {
        return Err(CliError::failed(
            "no AVDs found; create one first: avdmanager create avd -n pixel -k 'system-images;android-33;google_apis;x86_64' -d pixel_6",
        ));
    }
    let args = boot_args(opts);
    let cmdline = tools::format_command(&emulator, &args);
    if opts.dry_run {
        println!("{cmdline}");
        return Ok(());
    }
    let adb = require_adb(sdk)?;
    // Headless/automation boot: emulator output would interleave with our progress line, so keep
    // it quiet. A non-zero exit is reported with a hint to run the emulator directly.
    let mut child = Command::new(&emulator)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| CliError::failed(format!("cannot start {}: {e}", emulator.display())))?;
    let serial = format!("emulator-{}", opts.port);
    println!("starting: {cmdline}");
    println!("waiting for {serial} (up to {}s) ...", opts.wait_secs);
    let deadline = Instant::now() + Duration::from_secs(opts.wait_secs.max(1));
    loop {
        if boot_completed(&adb, &serial) {
            println!("booted {serial} (AVD {})", opts.avd);
            println!("next: platform-dev android install <apk> --serial {serial}");
            return Ok(());
        }
        if let Ok(Some(status)) = child.try_wait() {
            if !status.success() {
                return Err(CliError::failed(format!(
                    "emulator exited with {status} before {serial} booted; run the emulator directly to see the error (check /dev/kvm and that the AVD system image is installed)"
                )));
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            return Err(CliError::failed(format!(
                "timed out after {}s waiting for {serial} (AVD {}); check `platform-dev android devices` and `/dev/kvm`",
                opts.wait_secs, opts.avd
            )));
        }
        thread::sleep(Duration::from_millis(BOOT_POLL_MS));
    }
}

/// Options for `android install`.
#[derive(Debug, Clone)]
pub struct InstallOpts {
    pub apk: PathBuf,
    pub serial: Option<String>,
    pub reinstall: bool,
}

/// Build adb argv for [`InstallOpts`].
pub fn install_args(opts: &InstallOpts) -> Vec<String> {
    let mut args = tools::serial_args(opts.serial.as_deref());
    args.push("install".to_string());
    if opts.reinstall {
        args.push("-r".to_string());
    }
    args.push(opts.apk.display().to_string());
    args
}

/// `platform-dev android install <apk>`
pub fn cmd_install(sdk: &Sdk, opts: &InstallOpts) -> Result<(), CliError> {
    if !opts.apk.is_file() {
        return Err(CliError::failed(format!("APK not found: {}", opts.apk.display())));
    }
    let adb = require_adb(sdk)?;
    let args = install_args(opts);
    let out = tools::run_capture(&adb, &tools::as_strs(&args))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !stdout.trim().is_empty() {
        print!("{stdout}");
    }
    if !stderr.trim().is_empty() {
        eprint!("{stderr}");
    }
    if !out.status.success() {
        let detail = if !stderr.trim().is_empty() { stderr.trim().to_string() } else { stdout.trim().to_string() };
        return Err(CliError::failed(format!("adb install failed ({}): {detail}", out.status)));
    }
    let target = opts.serial.as_deref().unwrap_or("default device");
    println!("installed: {} -> {target}", opts.apk.display());
    Ok(())
}

/// Options for `android logcat`.
#[derive(Debug, Clone)]
pub struct LogcatOpts {
    pub serial: Option<String>,
    pub lines: u64,
    pub tag: Option<String>,
    pub follow: bool,
    pub clear: bool,
}

/// Build adb argv for [`LogcatOpts`].
pub fn logcat_args(opts: &LogcatOpts) -> Vec<String> {
    let mut args = tools::serial_args(opts.serial.as_deref());
    args.push("logcat".to_string());
    if opts.follow {
        if let Some(tag) = opts.tag.as_deref().filter(|t| !t.is_empty()) {
            args.push("-s".to_string());
            args.push(tag.to_string());
        }
    } else {
        args.push("-d".to_string());
        args.push("-t".to_string());
        args.push(opts.lines.to_string());
        if let Some(tag) = opts.tag.as_deref().filter(|t| !t.is_empty()) {
            args.push("-s".to_string());
            args.push(tag.to_string());
        }
    }
    args
}

/// `platform-dev android logcat`
pub fn cmd_logcat(sdk: &Sdk, opts: &LogcatOpts) -> Result<(), CliError> {
    let adb = require_adb(sdk)?;
    if opts.clear {
        let mut args = tools::serial_args(opts.serial.as_deref());
        args.extend(["logcat".to_string(), "-c".to_string()]);
        let out = tools::run_capture(&adb, &tools::as_strs(&args))?;
        if !out.status.success() {
            return Err(CliError::failed(format!(
                "adb logcat -c failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
    }
    let args = logcat_args(opts);
    if opts.follow {
        let status = tools::run_inherit(&adb, &args)?;
        if !status.success() {
            return Err(CliError::failed(format!("adb logcat exited with {status}")));
        }
        return Ok(());
    }
    let out = tools::run_capture(&adb, &tools::as_strs(&args))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    print!("{stdout}");
    if !stderr.trim().is_empty() {
        eprint!("{stderr}");
    }
    if !out.status.success() {
        return Err(CliError::failed(format!("adb logcat failed ({}): {}", out.status, stderr.trim())));
    }
    Ok(())
}

/// Options for `android shot`.
#[derive(Debug, Clone)]
pub struct ShotOpts {
    pub out: PathBuf,
    pub serial: Option<String>,
}

/// `platform-dev android shot [--out FILE]`
pub fn cmd_shot(sdk: &Sdk, opts: &ShotOpts) -> Result<(), CliError> {
    let adb = require_adb(sdk)?;
    if let Some(parent) = opts.out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| CliError::failed(format!("cannot create {}: {e}", parent.display())))?;
        }
    }
    let file = fs::File::create(&opts.out)
        .map_err(|e| CliError::failed(format!("cannot write {}: {e}", opts.out.display())))?;
    let mut args = tools::serial_args(opts.serial.as_deref());
    args.extend(["exec-out".to_string(), "screencap".to_string(), "-p".to_string()]);
    let child = Command::new(&adb)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| CliError::failed(format!("cannot run adb: {e}")))?;
    let out = child.wait_with_output().map_err(|e| CliError::failed(format!("waiting for adb screenshot: {e}")))?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        let _ = fs::remove_file(&opts.out);
        return Err(CliError::failed(format!("adb screencap failed ({}): {}", out.status, stderr.trim())));
    }
    let bytes =
        fs::metadata(&opts.out).map_err(|e| CliError::failed(format!("screenshot {}: {e}", opts.out.display())))?.len();
    if bytes == 0 {
        let _ = fs::remove_file(&opts.out);
        return Err(CliError::failed("adb screencap returned no data (is a device booted and authorised?)"));
    }
    let mut head = [0u8; 8];
    let mut f = fs::File::open(&opts.out).map_err(|e| CliError::failed(format!("open {}: {e}", opts.out.display())))?;
    let _ = f.read_exact(&mut head);
    if head != PNG_MAGIC {
        let _ = fs::remove_file(&opts.out);
        return Err(CliError::failed(format!(
            "adb screencap did not return a PNG ({bytes} bytes); the device may be offline or the adb build may mangle binary output"
        )));
    }
    let target = opts.serial.as_deref().unwrap_or("default device");
    println!("saved {} ({bytes} bytes) from {target}", opts.out.display());
    Ok(())
}

/// Options for `android shell`.
#[derive(Debug, Clone)]
pub struct ShellOpts {
    pub serial: Option<String>,
    pub command: Vec<String>,
}

/// `platform-dev android shell <cmd...>`
pub fn cmd_shell(sdk: &Sdk, opts: &ShellOpts) -> Result<(), CliError> {
    if opts.command.is_empty() {
        return Err(CliError::usage(
            "android shell needs a command, for example: platform-dev android shell getprop ro.build.version.release",
        ));
    }
    let adb = require_adb(sdk)?;
    let mut args = tools::serial_args(opts.serial.as_deref());
    args.push("shell".to_string());
    args.extend(opts.command.iter().cloned());
    let status = tools::run_inherit(&adb, &args)?;
    if !status.success() {
        let code = status.code().and_then(|c| u8::try_from(c).ok()).filter(|c| *c != 0).unwrap_or(tools::EXIT_FAIL);
        return Err(CliError::new(code, format!("adb shell exited with {status}")));
    }
    Ok(())
}

/// Mapping from a Rust Android target triple to its NDK clang wrapper prefix and env suffix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NdkTarget {
    pub clang_prefix: &'static str,
    pub env_suffix: &'static str,
}

/// Map a Rust target triple to its NDK clang prefix (`aarch64-linux-android` -> same, API 26 ->
/// `aarch64-linux-android26-clang`).
pub fn ndk_target(target: &str) -> Option<NdkTarget> {
    match target {
        "aarch64-linux-android" => {
            Some(NdkTarget { clang_prefix: "aarch64-linux-android", env_suffix: "AARCH64_LINUX_ANDROID" })
        }
        "armv7-linux-androideabi" | "armv7a-linux-androideabi" => {
            Some(NdkTarget { clang_prefix: "armv7a-linux-androideabi", env_suffix: "ARMV7_LINUX_ANDROIDEABI" })
        }
        "x86_64-linux-android" => {
            Some(NdkTarget { clang_prefix: "x86_64-linux-android", env_suffix: "X86_64_LINUX_ANDROID" })
        }
        "i686-linux-android" => {
            Some(NdkTarget { clang_prefix: "i686-linux-android", env_suffix: "I686_LINUX_ANDROID" })
        }
        _ => None,
    }
}

/// Resolved NDK cross-compile environment for one target and API level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NdkEnv {
    pub sdk: String,
    pub ndk: String,
    pub target: String,
    pub api: u32,
    pub clang: String,
    pub ar: String,
    pub ranlib: String,
    pub exports: BTreeMap<String, String>,
}

/// Resolve the NDK clang wrapper and environment variables for `target` at `api`.
pub fn ndk_env(sdk: &Sdk, target: &str, api: u32) -> Result<NdkEnv, CliError> {
    let map = ndk_target(target)
        .ok_or_else(|| CliError::usage(format!("unsupported android target '{target}' (aarch64-linux-android, armv7-linux-androideabi, x86_64-linux-android, i686-linux-android)")))?;
    let ndk = sdk.ndk().ok_or_else(|| {
        CliError::failed(format!(
            "Android NDK not found under {}/ndk; install one: sdkmanager 'ndk;27.0.12077973'",
            tools::display_path(&sdk.root)
        ))
    })?;
    let host_tag = if tools::is_macos() { "darwin-x86_64" } else { "linux-x86_64" };
    let bin = ndk.join("toolchains/llvm/prebuilt").join(host_tag).join("bin");
    let clang = bin.join(format!("{}{}-clang", map.clang_prefix, api));
    if !clang.is_file() {
        let mut found: Vec<String> = fs::read_dir(&bin)
            .ok()
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|n| n.starts_with(map.clang_prefix) && n.ends_with("-clang"))
                    .collect()
            })
            .unwrap_or_default();
        found.sort();
        let hint = if found.is_empty() {
            "no clang wrappers for this target under the NDK bin dir".to_string()
        } else {
            format!("found: {}", found.join(", "))
        };
        return Err(CliError::failed(format!(
            "NDK clang wrapper not found at {}; check the NDK version and --api ({hint})",
            tools::display_path(&clang)
        )));
    }
    let llvm_ar = bin.join("llvm-ar");
    let llvm_ranlib = bin.join("llvm-ranlib");
    let suffix = map.env_suffix;
    // The `cc` crate reads lowercase `CC_<target>` / `AR_<target>` / `RANLIB_<target>`;
    // cargo reads `CARGO_TARGET_<TARGET>_LINKER` in uppercase.
    let lower = target.replace('-', "_");
    let mut exports = BTreeMap::new();
    exports.insert("ANDROID_HOME".to_string(), sdk.root.display().to_string());
    exports.insert("ANDROID_NDK_ROOT".to_string(), ndk.display().to_string());
    exports.insert(format!("CC_{lower}"), clang.display().to_string());
    exports.insert(format!("AR_{lower}"), llvm_ar.display().to_string());
    exports.insert(format!("RANLIB_{lower}"), llvm_ranlib.display().to_string());
    exports.insert(format!("CARGO_TARGET_{suffix}_LINKER"), clang.display().to_string());
    Ok(NdkEnv {
        sdk: sdk.root.display().to_string(),
        ndk: ndk.display().to_string(),
        target: target.to_string(),
        api,
        clang: clang.display().to_string(),
        ar: llvm_ar.display().to_string(),
        ranlib: llvm_ranlib.display().to_string(),
        exports,
    })
}

/// `platform-dev android ndk-env`
pub fn cmd_ndk_env(sdk: &Sdk, target: &str, api: u32, json: bool) -> Result<(), CliError> {
    let env = ndk_env(sdk, target, api)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&env).unwrap_or_default());
        return Ok(());
    }
    for (k, v) in &env.exports {
        println!("export {k}={}", tools::shell_quote(v));
    }
    println!("# then: cargo build --target {} --release", env.target);
    Ok(())
}

/// Options for `android gradle`.
#[derive(Debug, Clone)]
pub struct GradleOpts {
    pub dir: Option<PathBuf>,
    pub task: Option<String>,
    pub release: bool,
    pub dry_run: bool,
}

/// `platform-dev android gradle`
pub fn cmd_gradle(opts: &GradleOpts) -> Result<(), CliError> {
    let dir = match &opts.dir {
        Some(d) => d.clone(),
        None => env::current_dir().map_err(|e| CliError::failed(format!("current directory: {e}")))?,
    };
    let gradlew = dir.join("gradlew");
    if !gradlew.is_file() {
        return Err(CliError::failed(format!(
            "no ./gradlew in {}: add the Gradle wrapper (`gradle wrapper`) or pass --dir",
            dir.display()
        )));
    }
    if !tools::is_executable(&gradlew) {
        return Err(CliError::failed(format!("{} is not executable (chmod +x gradlew)", gradlew.display())));
    }
    let task = opts.task.clone().unwrap_or_else(|| {
        if opts.release {
            "assembleRelease".to_string()
        } else {
            "assembleDebug".to_string()
        }
    });
    if opts.dry_run {
        println!("./gradlew {task}   # in {}", dir.display());
        return Ok(());
    }
    println!("running ./gradlew {task} in {}", dir.display());
    let args = vec![task.clone()];
    let status = tools::run_inherit_in(&dir, &gradlew, &args)?;
    if !status.success() {
        return Err(CliError::failed(format!("gradle task {task} failed ({status})")));
    }
    Ok(())
}

/// Options for `android scrcpy`.
#[derive(Debug, Clone)]
pub struct ScrcpyOpts {
    pub serial: Option<String>,
    pub extra: Vec<String>,
    pub dry_run: bool,
}

/// `platform-dev android scrcpy`
pub fn cmd_scrcpy(opts: &ScrcpyOpts) -> Result<(), CliError> {
    let scrcpy = crate::phone::resolve_scrcpy()?;
    crate::phone::warn_if_old_scrcpy(&scrcpy);
    let mut args = tools::serial_args(opts.serial.as_deref());
    args.extend(opts.extra.iter().cloned());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_avd_names_and_ignores_noise() {
        let text = "# comment\npixel_8\n\nTablet_API_33\n- flag\n";
        assert_eq!(parse_avds(text), vec!["pixel_8", "Tablet_API_33"]);
    }

    #[test]
    fn parses_adb_devices_l() {
        let text = "List of devices attached\nemulator-5554          device product:sdk_gphone64_x86_64 model:sdk_gphone64_x86_64 device:emu64xa transport_id:1\nR58M12345AB            unauthorized transport_id:2\n\n";
        let devs = parse_devices(text);
        assert_eq!(devs.len(), 2);
        assert_eq!(devs[0].serial, "emulator-5554");
        assert_eq!(devs[0].state, "device");
        assert_eq!(devs[0].model.as_deref(), Some("sdk_gphone64_x86_64"));
        assert_eq!(devs[0].transport_id.as_deref(), Some("1"));
        assert_eq!(devs[1].serial, "R58M12345AB");
        assert_eq!(devs[1].state, "unauthorized");
        assert_eq!(devs[1].model, None);
    }

    #[test]
    fn boot_args_headless_and_cold() {
        let opts = BootOpts {
            avd: "pixel".into(),
            headless: true,
            cold: true,
            port: 5556,
            wait_secs: 5,
            gpu: None,
            dry_run: true,
        };
        let args = boot_args(&opts);
        assert_eq!(
            args,
            vec!["-avd", "pixel", "-port", "5556", "-no-snapshot", "-no-window", "-gpu", "swiftshader_indirect"]
        );
    }

    #[test]
    fn boot_args_windowed_defaults() {
        let opts = BootOpts {
            avd: "pixel".into(),
            headless: false,
            cold: false,
            port: 5554,
            wait_secs: 5,
            gpu: Some("host".into()),
            dry_run: false,
        };
        let args = boot_args(&opts);
        assert!(args.contains(&"-no-snapshot-save".to_string()));
        assert!(!args.contains(&"-no-window".to_string()));
        let gpu_pos = args.iter().position(|a| a == "-gpu").unwrap();
        assert_eq!(args[gpu_pos + 1], "host");
    }

    #[test]
    fn install_args_default_reinstalls() {
        let args = install_args(&InstallOpts {
            apk: PathBuf::from("/tmp/app.apk"),
            serial: Some("emulator-5554".into()),
            reinstall: true,
        });
        assert_eq!(args, vec!["-s", "emulator-5554", "install", "-r", "/tmp/app.apk"]);
    }

    #[test]
    fn logcat_args_dump_and_follow() {
        let dump =
            LogcatOpts { serial: None, lines: 50, tag: Some("ActivityManager".into()), follow: false, clear: false };
        assert_eq!(logcat_args(&dump), vec!["logcat", "-d", "-t", "50", "-s", "ActivityManager"]);
        let follow =
            LogcatOpts { serial: Some("emulator-5554".into()), lines: 50, tag: None, follow: true, clear: false };
        assert_eq!(logcat_args(&follow), vec!["-s", "emulator-5554", "logcat"]);
    }

    #[test]
    fn ndk_target_mapping() {
        let a = ndk_target("aarch64-linux-android").unwrap();
        assert_eq!(a.clang_prefix, "aarch64-linux-android");
        assert_eq!(a.env_suffix, "AARCH64_LINUX_ANDROID");
        let arm = ndk_target("armv7-linux-androideabi").unwrap();
        assert_eq!(arm.clang_prefix, "armv7a-linux-androideabi");
        assert!(ndk_target("x86_64-unknown-linux-gnu").is_none());
    }

    #[test]
    fn version_key_orders_numerically() {
        let mut v = vec!["23.1.7779620", "27.0.12077973", "9.9.9"];
        v.sort_by_key(|s| version_key(s));
        assert_eq!(v, vec!["9.9.9", "23.1.7779620", "27.0.12077973"]);
    }
}
