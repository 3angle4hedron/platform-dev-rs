#![cfg(unix)]
//! Integration tests: drive the built `platform-dev` binary against fake SDK trees and stub
//! tools on PATH so every command is exercised deterministically on any Linux/macOS CI host.

#![cfg(unix)] // unix-only test harness (chmod +x shims)

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_platform-dev")
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str], envs: &[(&str, &str)]) -> Out {
    let mut c = Command::new(bin());
    c.args(args);
    for (k, v) in envs {
        c.env(k, v);
    }
    let o = c.output().expect("spawn platform-dev");
    Out {
        code: o.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("platform-dev-it-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(unix)]
fn write_script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).unwrap();
    }
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn fakebin(tag: &str) -> PathBuf {
    let d = tmpdir(&format!("{tag}-bin"));
    fs::create_dir_all(&d).unwrap();
    d
}

fn path_with(dir: &Path) -> String {
    let base = std::env::var("PATH").unwrap_or_default();
    format!("{}:{base}", dir.display())
}

const FAKE_ADB: &str = r#"#!/bin/sh
printf 'adb %s\n' "$*" >> "${FAKE_LOG:-/dev/null}"
if [ "$1" = "-s" ]; then shift 2; fi
case "$1" in
  devices)
    echo "List of devices attached"
    echo "emulator-5554          device product:sdk_gphone64_x86_64 model:sdk_gphone64_x86_64 device:emu64xa transport_id:1"
    echo "R58M12345AB            unauthorized transport_id:2"
    ;;
  install)
    echo "Performing Streamed Install"
    echo "Success"
    ;;
  logcat)
    if [ "$2" = "-c" ]; then exit 0; fi
    echo "12-18 10:00:00.000  1000  1000 I ActivityManager: fake log line"
    ;;
  exec-out)
    if [ "${FAKE_PNG:-1}" = "0" ]; then printf 'not a png'; else printf '\211PNG\r\n\032\nfakedata'; fi
    ;;
  shell)
    if [ "$2" = "getprop" ] && [ "$3" = "sys.boot_completed" ]; then
      echo "${FAKE_BOOT_COMPLETED:-1}"
    else
      echo "shell $*"
    fi
    ;;
esac
exit "${FAKE_ADB_EXIT:-0}"
"#;

const FAKE_EMULATOR: &str = r#"#!/bin/sh
printf 'emulator %s\n' "$*" >> "${FAKE_LOG:-/dev/null}"
case "$1" in
  -list-avds)
    if [ -n "$FAKE_AVDS" ]; then printf '%s\n' "$FAKE_AVDS"; else printf 'pixel-test\ntablet-test\n'; fi
    ;;
  -version)
    echo "Android emulator version 0.0.0-fake (test)"
    ;;
  *)
    exit "${FAKE_EMULATOR_EXIT:-0}"
    ;;
esac
"#;

const FAKE_RUSTUP_INSTALLED: &str = r#"#!/bin/sh
printf 'rustup %s\n' "$*" >> "${FAKE_LOG:-/dev/null}"
case "$1 $2" in
  "target list") printf '%s\n' aarch64-linux-android x86_64-pc-windows-gnu x86_64-unknown-linux-gnu ;;
  "target add") exit 0 ;;
esac
exit 0
"#;

const FAKE_RUSTUP_MISSING: &str = r#"#!/bin/sh
printf 'rustup %s\n' "$*" >> "${FAKE_LOG:-/dev/null}"
case "$1 $2" in
  "target list") printf '%s\n' x86_64-unknown-linux-gnu ;;
  "target add") exit 0 ;;
esac
exit 0
"#;

const FAKE_GCC: &str = "#!/bin/sh\nprintf 'mingw-gcc %s\\n' \"$*\" >> \"${FAKE_LOG:-/dev/null}\"\nexit 0\n";
const FAKE_WINE: &str = "#!/bin/sh\nprintf 'wine %s\\n' \"$*\" >> \"${FAKE_LOG:-/dev/null}\"\nexit 0\n";
const FAKE_SCRCPY: &str = "#!/bin/sh\nprintf 'scrcpy %s\\n' \"$*\" >> \"${FAKE_LOG:-/dev/null}\"\nexit 0\n";
const FAKE_QEMU_IMG: &str = r#"#!/bin/sh
printf 'qemu-img %s\n' "$*" >> "${FAKE_LOG:-/dev/null}"
for a in "$@"; do
  case "$a" in
    *.qcow2) : > "$a" ;;
  esac
done
exit 0
"#;
const FAKE_QEMU_SYSTEM: &str = "#!/bin/sh\nprintf 'qemu-system %s\\n' \"$*\" >> \"${FAKE_LOG:-/dev/null}\"\nexit 0\n";

/// Fake qemu-img that creates only the target disk (skips the `-b` backing operand).
const FAKE_QEMU_IMG_VM: &str = r#"#!/bin/sh
printf 'qemu-img %s\n' "$*" >> "${FAKE_LOG:-/dev/null}"
prev=""
for a in "$@"; do
  if [ "$prev" != "-b" ] && [ "$prev" != "-F" ]; then
    case "$a" in
      *.qcow2) : > "$a" ;;
    esac
  fi
  prev="$a"
done
exit 0
"#;

/// Fake qemu-system-x86_64 that logs its argv and stays alive until killed (stand-in VM).
const FAKE_QEMU_SYSTEM_VM: &str = r#"#!/bin/sh
printf 'qemu-system %s\n' "$*" >> "${FAKE_LOG:-/dev/null}"
exec sleep 30
"#;

/// Fake docker CLI for container tests.
const FAKE_DOCKER: &str = r#"#!/bin/sh
printf 'docker %s\n' "$*" >> "${FAKE_LOG:-/dev/null}"
case "$1" in
  info) echo "29.1.3" ;;
  ps)
    case "$*" in
      *json*) echo '{"ID":"abc123","Names":"sandbox","Image":"ubuntu:24.04","Status":"Up 1 minute"}' ;;
    esac
    ;;
esac
exit 0
"#;

/// Fake Android SDK with adb, emulator, cmdline-tools, build-tools, platforms, system-images
/// and an NDK tree with the aarch64 clang wrapper for API 26.
fn fake_sdk(tag: &str) -> PathBuf {
    let root = tmpdir(&format!("{tag}-sdk"));
    for d in [
        "platform-tools",
        "emulator",
        "cmdline-tools/latest/bin",
        "build-tools/36.1.0",
        "platforms/android-33",
        "system-images/android-33/google_apis/x86_64",
        "ndk/27.0.12077973/toolchains/llvm/prebuilt/linux-x86_64/bin",
        "ndk/27.0.12077973/toolchains/llvm/prebuilt/darwin-x86_64/bin",
    ] {
        fs::create_dir_all(root.join(d)).unwrap();
    }
    write_script(&root.join("platform-tools/adb"), FAKE_ADB);
    write_script(&root.join("emulator/emulator"), FAKE_EMULATOR);
    write_script(&root.join("cmdline-tools/latest/bin/avdmanager"), "#!/bin/sh\nexit 0\n");
    write_script(&root.join("cmdline-tools/latest/bin/sdkmanager"), "#!/bin/sh\nexit 0\n");
    for host in ["linux-x86_64", "darwin-x86_64"] {
        let b = root.join("ndk/27.0.12077973/toolchains/llvm/prebuilt").join(host).join("bin");
        for f in ["aarch64-linux-android26-clang", "aarch64-linux-android27-clang", "llvm-ar", "llvm-ranlib"] {
            write_script(&b.join(f), "#!/bin/sh\nexit 0\n");
        }
    }
    root
}

fn log_text(log: &Path) -> String {
    fs::read_to_string(log).unwrap_or_default()
}

fn parse_json(out: &Out) -> serde_json::Value {
    serde_json::from_str(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}):\nstdout:\n{}\nstderr:\n{}", out.stdout, out.stderr))
}

#[test]
fn version_and_help() {
    let v = run(&["--version"], &[]);
    assert_eq!(v.code, 0);
    assert_eq!(v.stdout.trim(), format!("platform-dev {}", env!("CARGO_PKG_VERSION")));
    let h = run(&["--help"], &[]);
    assert_eq!(h.code, 0);
    for word in ["doctor", "targets", "android", "apple", "windows", "linux", "skill"] {
        assert!(h.stdout.contains(word), "help missing {word}:\n{}", h.stdout);
    }
}

#[test]
fn doctor_json_reports_host_and_platforms() {
    let sdk = fake_sdk("doctor");
    let fb = fakebin("doctor");
    write_script(&fb.join("rustup"), FAKE_RUSTUP_INSTALLED);
    write_script(&fb.join("x86_64-w64-mingw32-gcc"), FAKE_GCC);
    write_script(&fb.join("wine"), FAKE_WINE);
    let path = path_with(&fb);
    let out = run(&["doctor", "--json"], &[("PLATFORM_DEV_ANDROID_SDK", sdk.to_str().unwrap()), ("PATH", &path)]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let v = parse_json(&out);
    assert_eq!(v["tool"], "platform-dev");
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["host"]["os"], std::env::consts::OS);
    assert_eq!(v["android"]["sdk_exists"], true);
    assert_eq!(v["android"]["avds"], serde_json::json!(["pixel-test", "tablet-test"]));
    assert_eq!(v["android"]["latest_build_tools"], "36.1.0");
    assert!(v["android"]["ndk"].as_str().unwrap().ends_with("27.0.12077973"));
    assert!(v["android"]["system_images"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!("android-33;google_apis;x86_64")));
    assert_eq!(v["android"]["avds_source"], "emulator");
    if std::env::consts::OS != "macos" {
        assert_eq!(v["apple"]["available"], false);
        assert!(v["apple"]["reason"].as_str().unwrap().contains("requires a macOS host"));
    }
    assert_eq!(v["windows"]["rust_target"], "x86_64-pc-windows-gnu");
    assert_eq!(v["windows"]["rust_target_installed"], true);
    assert!(v["linux"]["kvm"].is_boolean());
    assert!(v["linux"]["qemu_system"].is_null() || v["linux"]["qemu_system"].is_string());

    let human = run(&["doctor"], &[("PLATFORM_DEV_ANDROID_SDK", sdk.to_str().unwrap()), ("PATH", &path)]);
    assert_eq!(human.code, 0);
    assert!(human.stdout.contains(&format!("platform-dev {}", env!("CARGO_PKG_VERSION"))));
    assert!(human.stdout.contains("Android"));
    assert!(human.stdout.contains("pixel-test"));
    assert!(human.stdout.contains("Windows"));
    assert!(human.stdout.contains("Linux"));
}

#[test]
fn targets_lists_four_platforms() {
    let sdk = fake_sdk("targets");
    let fb = fakebin("targets");
    write_script(&fb.join("rustup"), FAKE_RUSTUP_INSTALLED);
    write_script(&fb.join("x86_64-w64-mingw32-gcc"), FAKE_GCC);
    write_script(&fb.join("wine"), FAKE_WINE);
    let path = path_with(&fb);
    let out = run(&["targets", "--json"], &[("PLATFORM_DEV_ANDROID_SDK", sdk.to_str().unwrap()), ("PATH", &path)]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let v = parse_json(&out);
    let rows = v["targets"].as_array().unwrap();
    let names: Vec<&str> = rows.iter().map(|r| r["platform"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["android", "apple", "windows", "linux"]);
    let row = |p: &str| rows.iter().find(|r| r["platform"] == p).unwrap().clone();
    assert_eq!(row("android")["available"], true);
    assert!(row("android")["toolchain"].as_str().unwrap().contains("rust target installed"));
    assert_eq!(row("windows")["available"], true);
    if std::env::consts::OS != "macos" {
        assert_eq!(row("apple")["available"], false);
        assert!(row("apple")["summary"].as_str().unwrap().contains("requires a macOS host"));
    }
    if std::env::consts::OS == "linux" {
        assert_eq!(row("linux")["available"], true);
    }
    let human = run(&["targets"], &[("PLATFORM_DEV_ANDROID_SDK", sdk.to_str().unwrap()), ("PATH", &path)]);
    assert_eq!(human.code, 0);
    assert!(human.stdout.contains("PLATFORM"));
    assert!(human.stdout.contains("android"));
}

#[test]
fn android_list_avds_from_emulator_and_fallback() {
    let sdk = fake_sdk("avds");
    let fb = fakebin("avds");
    let path = path_with(&fb);
    let out = run(
        &["android", "list-avds", "--json"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk.to_str().unwrap()), ("PATH", &path)],
    );
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let v = parse_json(&out);
    assert_eq!(v["avds"], serde_json::json!(["pixel-test", "tablet-test"]));
    assert_eq!(v["source"], "emulator");
    let human = run(&["android", "list-avds"], &[("PLATFORM_DEV_ANDROID_SDK", sdk.to_str().unwrap()), ("PATH", &path)]);
    assert!(human.stdout.contains("pixel-test"));
    assert!(human.stdout.contains("tablet-test"));

    // No emulator binary: fall back to ~/.android/avd/*.ini
    let empty_sdk = tmpdir("avds-empty");
    let home = tmpdir("avds-home");
    fs::create_dir_all(home.join(".android/avd/demo.avd")).unwrap();
    fs::write(home.join(".android/avd/demo.ini"), "path=/tmp/demo.avd\n").unwrap();
    let fallback = run(
        &["android", "list-avds", "--json"],
        &[
            ("PLATFORM_DEV_ANDROID_SDK", empty_sdk.to_str().unwrap()),
            ("HOME", home.to_str().unwrap()),
            ("PATH", "/usr/bin:/bin"),
        ],
    );
    assert_eq!(fallback.code, 0, "stderr: {}", fallback.stderr);
    let v = parse_json(&fallback);
    assert_eq!(v["avds"], serde_json::json!(["demo"]));
    assert_eq!(v["source"], "avd-dir");
}

#[test]
fn android_devices_parses_table() {
    let sdk = fake_sdk("devices");
    let fb = fakebin("devices");
    let path = path_with(&fb);
    let out =
        run(&["android", "devices", "--json"], &[("PLATFORM_DEV_ANDROID_SDK", sdk.to_str().unwrap()), ("PATH", &path)]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let v = parse_json(&out);
    let devs = v["devices"].as_array().unwrap();
    assert_eq!(devs.len(), 2);
    assert_eq!(devs[0]["serial"], "emulator-5554");
    assert_eq!(devs[0]["state"], "device");
    assert_eq!(devs[0]["model"], "sdk_gphone64_x86_64");
    assert_eq!(devs[1]["serial"], "R58M12345AB");
    assert_eq!(devs[1]["state"], "unauthorized");
    let human = run(&["android", "devices"], &[("PLATFORM_DEV_ANDROID_SDK", sdk.to_str().unwrap()), ("PATH", &path)]);
    assert_eq!(human.code, 0);
    assert!(human.stdout.contains("emulator-5554"));
    assert!(human.stdout.contains("SERIAL"));
}

#[test]
fn android_boot_dry_run_and_wait() {
    let sdk = fake_sdk("boot");
    let fb = fakebin("boot");
    let log = tmpdir("boot-log").join("fake.log");
    let path = path_with(&fb);
    let sdk_env = sdk.to_str().unwrap();
    let log_env = log.to_str().unwrap().to_string();

    let dry = run(
        &["android", "boot", "pixel-test", "--headless", "--cold", "--dry-run"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path), ("FAKE_LOG", &log_env)],
    );
    assert_eq!(dry.code, 0, "stderr: {}", dry.stderr);
    for want in ["-avd pixel-test", "-no-snapshot", "-no-window", "-gpu swiftshader_indirect"] {
        assert!(dry.stdout.contains(want), "dry-run missing {want}:\n{}", dry.stdout);
    }
    assert!(!dry.stdout.contains("-no-snapshot-save"));
    assert!(!log_text(&log).contains("-avd pixel-test"), "dry-run must not start the emulator");

    let boot = run(
        &["android", "boot", "pixel-test", "--headless", "--wait", "10", "--port", "5554"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path), ("FAKE_LOG", &log_env), ("FAKE_BOOT_COMPLETED", "1")],
    );
    assert_eq!(boot.code, 0, "stderr: {}", boot.stderr);
    assert!(boot.stdout.contains("booted emulator-5554"), "stdout:\n{}", boot.stdout);
    let logged = log_text(&log);
    assert!(logged.contains("emulator -avd pixel-test -port 5554 -no-snapshot-save -no-window"), "log:\n{logged}");
    assert!(logged.contains("adb -s emulator-5554 shell getprop sys.boot_completed"), "log:\n{logged}");

    let missing = run(
        &["android", "boot", "ghost", "--dry-run"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path), ("FAKE_LOG", &log_env)],
    );
    assert_eq!(missing.code, 2);
    assert!(missing.stderr.contains("not found"), "stderr: {}", missing.stderr);
    assert!(missing.stderr.contains("pixel-test"));
}

#[test]
fn android_boot_times_out_honestly() {
    let sdk = fake_sdk("boottimeout");
    let fb = fakebin("boottimeout");
    let log = tmpdir("boottimeout-log").join("fake.log");
    let path = path_with(&fb);
    let out = run(
        &["android", "boot", "pixel-test", "--headless", "--wait", "1"],
        &[
            ("PLATFORM_DEV_ANDROID_SDK", sdk.to_str().unwrap()),
            ("PATH", &path),
            ("FAKE_LOG", log.to_str().unwrap()),
            ("FAKE_BOOT_COMPLETED", "0"),
        ],
    );
    assert_eq!(out.code, 1, "stdout:\n{}\nstderr:\n{}", out.stdout, out.stderr);
    assert!(out.stderr.contains("timed out"), "stderr: {}", out.stderr);
}

#[test]
fn android_install_logcat_shell() {
    let sdk = fake_sdk("adbops");
    let fb = fakebin("adbops");
    let log = tmpdir("adbops-log").join("fake.log");
    let path = path_with(&fb);
    let sdk_env = sdk.to_str().unwrap();
    let log_env = log.to_str().unwrap().to_string();
    let apk = tmpdir("adbops-apk").join("app.apk");
    fs::write(&apk, b"PK fake apk").unwrap();

    let inst = run(
        &["android", "install", apk.to_str().unwrap(), "--serial", "emulator-5554"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path), ("FAKE_LOG", &log_env)],
    );
    assert_eq!(inst.code, 0, "stderr: {}", inst.stderr);
    assert!(inst.stdout.contains("Success"), "stdout:\n{}", inst.stdout);
    assert!(inst.stdout.contains("installed:"));
    let logged = log_text(&log);
    assert!(logged.contains("adb -s emulator-5554 install -r"), "log:\n{logged}");
    assert!(logged.contains("app.apk"));

    let logcat = run(
        &["android", "logcat", "--lines", "50", "--tag", "ActivityManager"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path), ("FAKE_LOG", &log_env)],
    );
    assert_eq!(logcat.code, 0, "stderr: {}", logcat.stderr);
    assert!(logcat.stdout.contains("fake log line"));
    assert!(log_text(&log).contains("adb logcat -d -t 50 -s ActivityManager"));

    let missing_apk = run(
        &["android", "install", "/nonexistent/nope.apk"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path), ("FAKE_LOG", &log_env)],
    );
    assert_eq!(missing_apk.code, 1);
    assert!(missing_apk.stderr.contains("APK not found"));

    let sh = run(
        &["android", "shell", "getprop", "ro.build.version.release"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path), ("FAKE_LOG", &log_env)],
    );
    assert_eq!(sh.code, 0, "stderr: {}", sh.stderr);
    assert!(sh.stdout.contains("shell getprop ro.build.version.release"), "stdout:\n{}", sh.stdout);
    assert!(log_text(&log).contains("adb shell getprop ro.build.version.release"));
}

#[test]
fn android_shot_writes_png_and_rejects_non_png() {
    let sdk = fake_sdk("shot");
    let fb = fakebin("shot");
    let log = tmpdir("shot-log").join("fake.log");
    let path = path_with(&fb);
    let sdk_env = sdk.to_str().unwrap();
    let log_env = log.to_str().unwrap().to_string();
    let out_png = tmpdir("shot-out").join("nested/shot.png");

    let out = run(
        &["android", "shot", "--out", out_png.to_str().unwrap(), "--serial", "emulator-5554"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path), ("FAKE_LOG", &log_env)],
    );
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let bytes = fs::read(&out_png).unwrap();
    assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]), "not PNG: {bytes:?}");
    assert!(out.stdout.contains("saved"), "stdout:\n{}", out.stdout);
    assert!(out.stdout.contains("bytes"));
    assert!(log_text(&log).contains("adb -s emulator-5554 exec-out screencap -p"));

    let bad_png = tmpdir("shot-bad").join("bad.png");
    let bad = run(
        &["android", "shot", "--out", bad_png.to_str().unwrap()],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path), ("FAKE_LOG", &log_env), ("FAKE_PNG", "0")],
    );
    assert_eq!(bad.code, 1, "stdout:\n{}\nstderr:\n{}", bad.stdout, bad.stderr);
    assert!(bad.stderr.contains("PNG") || bad.stderr.contains("not"), "stderr: {}", bad.stderr);
    assert!(!bad_png.exists(), "non-PNG capture must be removed");
}

#[test]
fn android_ndk_env_and_missing_ndk() {
    let sdk = fake_sdk("ndk");
    let fb = fakebin("ndk");
    let path = path_with(&fb);
    let sdk_env = sdk.to_str().unwrap();
    let out = run(
        &["android", "ndk-env", "--target", "aarch64-linux-android", "--api", "26"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path)],
    );
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    for want in [
        "export ANDROID_NDK_ROOT=",
        "export CC_aarch64_linux_android=",
        "aarch64-linux-android26-clang",
        "export AR_aarch64_linux_android=",
        "export RANLIB_aarch64_linux_android=",
        "export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=",
        "cargo build --target aarch64-linux-android --release",
    ] {
        assert!(out.stdout.contains(want), "ndk-env missing {want}:\n{}", out.stdout);
    }
    let json = run(
        &["android", "ndk-env", "--target", "aarch64-linux-android", "--api", "26", "--json"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path)],
    );
    assert_eq!(json.code, 0);
    let v = parse_json(&json);
    assert_eq!(v["target"], "aarch64-linux-android");
    assert_eq!(v["api"], 26);
    assert!(v["clang"].as_str().unwrap().ends_with("aarch64-linux-android26-clang"));
    assert!(v["exports"]["CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"].is_string());

    let bad_api =
        run(&["android", "ndk-env", "--api", "99"], &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path)]);
    assert_eq!(bad_api.code, 1);
    assert!(bad_api.stderr.contains("NDK clang wrapper not found"), "stderr: {}", bad_api.stderr);

    let no_ndk = tmpdir("ndk-empty");
    let missing =
        run(&["android", "ndk-env"], &[("PLATFORM_DEV_ANDROID_SDK", no_ndk.to_str().unwrap()), ("PATH", &path)]);
    assert_eq!(missing.code, 1);
    assert!(missing.stderr.contains("NDK not found"), "stderr: {}", missing.stderr);

    let bad_target = run(
        &["android", "ndk-env", "--target", "x86_64-unknown-linux-gnu"],
        &[("PLATFORM_DEV_ANDROID_SDK", sdk_env), ("PATH", &path)],
    );
    assert_eq!(bad_target.code, 2);
    assert!(bad_target.stderr.contains("unsupported android target"));
}

#[test]
fn android_gradle_and_scrcpy() {
    let fb = fakebin("gradle");
    let log = tmpdir("gradle-log").join("fake.log");
    let path = path_with(&fb);
    let log_env = log.to_str().unwrap().to_string();
    let proj = tmpdir("gradle-proj");
    write_script(
        &proj.join("gradlew"),
        "#!/bin/sh\nprintf 'gradlew %s\\n' \"$*\" >> \"${FAKE_LOG:-/dev/null}\"\necho BUILD SUCCESSFUL\nexit 0\n",
    );

    let dry = run(
        &["android", "gradle", "--dir", proj.to_str().unwrap(), "--release", "--dry-run"],
        &[("PATH", &path), ("FAKE_LOG", &log_env)],
    );
    let empty_home = tmpdir("gradle-home");
    let home_s = empty_home.to_str().unwrap();
    assert_eq!(dry.code, 0, "stderr: {}", dry.stderr);
    assert!(dry.stdout.contains("./gradlew assembleRelease"), "stdout:\n{}", dry.stdout);
    assert_eq!(log_text(&log), "");

    let real = run(
        &["android", "gradle", "--dir", proj.to_str().unwrap(), "--task", "testDebugUnitTest"],
        &[("PATH", &path), ("FAKE_LOG", &log_env), ("HOME", home_s)],
    );
    assert_eq!(real.code, 0, "stderr: {}", real.stderr);
    assert!(log_text(&log).contains("gradlew testDebugUnitTest"), "log:\n{}", log_text(&log));

    let no_wrapper = tmpdir("gradle-empty");
    let fail = run(&["android", "gradle", "--dir", no_wrapper.to_str().unwrap()], &[("PATH", &path)]);
    assert_eq!(fail.code, 1);
    assert!(fail.stderr.contains("./gradlew"), "stderr: {}", fail.stderr);

    write_script(&fb.join("scrcpy"), FAKE_SCRCPY);
    let scrcpy_dry = run(
        &["android", "scrcpy", "--serial", "emulator-5554", "--dry-run"],
        &[("PATH", &path), ("FAKE_LOG", &log_env), ("HOME", home_s)],
    );
    assert_eq!(scrcpy_dry.code, 0, "stderr: {}", scrcpy_dry.stderr);
    assert!(scrcpy_dry.stdout.contains("scrcpy -s emulator-5554"), "stdout:\n{}", scrcpy_dry.stdout);
    let scrcpy_run = run(
        &["android", "scrcpy", "--serial", "emulator-5554", "--", "--max-size", "1024"],
        &[("PATH", &path), ("FAKE_LOG", &log_env), ("HOME", home_s)],
    );
    assert_eq!(scrcpy_run.code, 0, "stderr: {}", scrcpy_run.stderr);
    assert!(log_text(&log).contains("scrcpy -s emulator-5554 --max-size 1024"), "log:\n{}", log_text(&log));

    let no_scrcpy = run(&["android", "scrcpy"], &[("PATH", "/nonexistent"), ("HOME", home_s)]);
    assert_eq!(no_scrcpy.code, 1);
    assert!(no_scrcpy.stderr.contains("scrcpy not found"));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn apple_sim_reports_macos_requirement_on_linux() {
    let list = run(&["apple", "sim", "list"], &[]);
    assert_eq!(list.code, 3, "stdout:\n{}\nstderr:\n{}", list.stdout, list.stderr);
    assert!(list.stdout.is_empty());
    assert!(list.stderr.contains("requires a macOS host with Xcode"), "stderr: {}", list.stderr);
    assert!(list.stderr.contains("this host is"), "stderr: {}", list.stderr);

    let json = run(&["apple", "sim", "list", "--json"], &[]);
    assert_eq!(json.code, 3);
    let v = parse_json(&json);
    assert_eq!(v["available"], false);
    assert_eq!(v["host"], std::env::consts::OS);
    assert!(v["reason"].as_str().unwrap().contains("macOS"));

    let check = run(&["apple", "check", "--json"], &[]);
    assert_eq!(check.code, 0);
    let v = parse_json(&check);
    assert_eq!(v["available"], false);
    assert!(v["reason"].as_str().unwrap().contains("macOS"));
    assert!(v["xcrun"].is_null());
    assert!(v["xcodebuild"].is_null());

    let boot = run(&["apple", "sim", "boot", "ABC-123"], &[]);
    assert_eq!(boot.code, 3);
    assert!(boot.stderr.contains("requires a macOS host"));

    let check_human = run(&["apple", "check"], &[]);
    assert_eq!(check_human.code, 0);
    assert!(check_human.stdout.contains("apple tools: unavailable"));
    assert!(check_human.stdout.contains("xcodebuild"));
}

#[test]
fn apple_scaffold_works_on_any_host() {
    let base = tmpdir("scaffold");
    let ios = base.join("ios");
    let out = run(&["apple", "scaffold", "ios-swiftui", "Demo", "--out", ios.to_str().unwrap()], &[]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    assert!(out.stdout.contains("scaffolded ios-swiftui Demo"));
    assert!(out.stdout.contains("next:"));
    let pkg = fs::read_to_string(ios.join("Package.swift")).unwrap();
    assert!(pkg.contains(".iOS(.v17)"), "pkg:\n{pkg}");
    let yml = fs::read_to_string(ios.join("project.yml")).unwrap();
    assert!(yml.contains("PRODUCT_BUNDLE_IDENTIFIER: com.example.demo"), "yml:\n{yml}");
    assert!(ios.join("Sources/DemoCore/App.swift").is_file());
    assert!(fs::read_to_string(ios.join("Sources/DemoCore/App.swift")).unwrap().contains("@main"));
    assert!(ios.join("Sources/DemoCore/ContentView.swift").is_file());

    let mac = base.join("mac");
    let out = run(&["apple", "scaffold", "macos-swiftui", "Demo", "--out", mac.to_str().unwrap()], &[]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let pkg = fs::read_to_string(mac.join("Package.swift")).unwrap();
    assert!(pkg.contains(".macOS(.v13)"), "pkg:\n{pkg}");
    assert!(mac.join("Sources/Demo/App.swift").is_file());

    let cli = base.join("cli");
    let out = run(&["apple", "scaffold", "swift-cli", "mytool", "--out", cli.to_str().unwrap()], &[]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    assert!(cli.join("Sources/mytool/main.swift").is_file());

    let cdir = base.join("c");
    let out = run(&["apple", "scaffold", "c", "ctool", "--out", cdir.to_str().unwrap()], &[]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    assert!(cdir.join("main.c").is_file());
    assert!(fs::read_to_string(cdir.join("Makefile")).unwrap().contains("\t$(CC) $(CFLAGS) -o $@ $<"));

    let overwrite = run(&["apple", "scaffold", "ios-swiftui", "Demo", "--out", ios.to_str().unwrap()], &[]);
    assert_eq!(overwrite.code, 1);
    assert!(overwrite.stderr.contains("refusing to overwrite"), "stderr: {}", overwrite.stderr);

    let bad_kind = run(&["apple", "scaffold", "rust-gui", "Demo", "--out", base.join("x").to_str().unwrap()], &[]);
    assert_eq!(bad_kind.code, 2);
    assert!(bad_kind.stderr.contains("unknown scaffold kind"), "stderr: {}", bad_kind.stderr);

    let bad_name = run(&["apple", "scaffold", "c", "1bad", "--out", base.join("y").to_str().unwrap()], &[]);
    assert_eq!(bad_name.code, 2);
    assert!(bad_name.stderr.contains("invalid project name"), "stderr: {}", bad_name.stderr);
}

#[test]
fn windows_setup_gnu_ready() {
    let fb = fakebin("wingnu");
    write_script(&fb.join("rustup"), FAKE_RUSTUP_INSTALLED);
    write_script(&fb.join("x86_64-w64-mingw32-gcc"), FAKE_GCC);
    write_script(&fb.join("wine"), FAKE_WINE);
    write_script(&fb.join("qemu-system-x86_64"), "#!/bin/sh\nexit 0\n");
    let path = path_with(&fb);
    let log = tmpdir("wingnu-log").join("fake.log");
    let out = run(&["windows", "setup-gnu", "--json"], &[("PATH", &path), ("FAKE_LOG", log.to_str().unwrap())]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let v = parse_json(&out);
    assert_eq!(v["ready"], true);
    assert_eq!(v["rust_target"], "x86_64-pc-windows-gnu");
    assert_eq!(v["rust_target_installed"], true);
    assert!(v["mingw_gcc"].as_str().unwrap().ends_with("x86_64-w64-mingw32-gcc"));
    assert!(v["wine"].as_str().unwrap().ends_with("wine"));
    assert_eq!(v["notes"], serde_json::json!([]));

    let human = run(&["windows", "setup-gnu"], &[("PATH", &path), ("FAKE_LOG", log.to_str().unwrap())]);
    assert_eq!(human.code, 0);
    assert!(human.stdout.contains("status: ready"), "stdout:\n{}", human.stdout);
    assert!(human.stdout.contains("cargo build --target x86_64-pc-windows-gnu --release"));
}

#[test]
fn windows_setup_gnu_missing_target_and_dry_run_install() {
    let fb = fakebin("wingnu-missing");
    write_script(&fb.join("rustup"), FAKE_RUSTUP_MISSING);
    write_script(&fb.join("x86_64-w64-mingw32-gcc"), FAKE_GCC);
    write_script(&fb.join("wine"), FAKE_WINE);
    let path = path_with(&fb);
    let log = tmpdir("wingnu-missing-log").join("fake.log");
    let out = run(&["windows", "setup-gnu", "--json"], &[("PATH", &path), ("FAKE_LOG", log.to_str().unwrap())]);
    assert_eq!(out.code, 1, "stdout:\n{}\nstderr:\n{}", out.stdout, out.stderr);
    let v = parse_json(&out);
    assert_eq!(v["ready"], false);
    assert_eq!(v["rust_target_installed"], false);
    let notes = v["notes"].as_array().unwrap();
    assert!(
        notes.iter().any(|n| n.as_str().unwrap().contains("rustup target add x86_64-pc-windows-gnu")),
        "notes: {notes:?}"
    );

    let dry = run(
        &["windows", "setup-gnu", "--install", "--dry-run"],
        &[("PATH", &path), ("FAKE_LOG", log.to_str().unwrap())],
    );
    assert_eq!(dry.code, 1);
    assert!(dry.stdout.contains("rustup target add x86_64-pc-windows-gnu"), "stdout:\n{}", dry.stdout);
    assert!(!log_text(&log).contains("rustup target add"), "dry-run must not add the target");
}

#[test]
fn windows_cross_and_run_wine() {
    let fb = fakebin("winrun");
    write_script(&fb.join("wine"), FAKE_WINE);
    let path = path_with(&fb);
    let log = tmpdir("winrun-log").join("fake.log");
    let proj = tmpdir("winrun-proj");

    let dry = run(&["windows", "cross", "--dir", proj.to_str().unwrap(), "--release", "--dry-run"], &[("PATH", &path)]);
    assert_eq!(dry.code, 0, "stderr: {}", dry.stderr);
    assert!(dry.stdout.contains("cargo build --target x86_64-pc-windows-gnu --release"), "stdout:\n{}", dry.stdout);
    assert_eq!(log_text(&log), "");

    let exe = proj.join("app.exe");
    fs::write(&exe, b"MZ fake").unwrap();
    let wine = run(
        &["windows", "run-wine", exe.to_str().unwrap(), "--", "--flag", "value"],
        &[("PATH", &path), ("FAKE_LOG", log.to_str().unwrap())],
    );
    assert_eq!(wine.code, 0, "stderr: {}", wine.stderr);
    assert!(log_text(&log).contains(&format!("wine {} --flag value", exe.display())), "log:\n{}", log_text(&log));

    let dry_wine = run(
        &["windows", "run-wine", exe.to_str().unwrap(), "--dry-run"],
        &[("PATH", &path), ("FAKE_LOG", log.to_str().unwrap())],
    );
    assert_eq!(dry_wine.code, 0);
    assert!(dry_wine.stdout.contains("wine"), "stdout:\n{}", dry_wine.stdout);
    assert!(!dry_wine.stdout.contains("--flag"));

    let missing_exe = run(&["windows", "run-wine", "/nonexistent/app.exe"], &[("PATH", &path)]);
    assert_eq!(missing_exe.code, 1);
    assert!(missing_exe.stderr.contains("exe not found"));

    let no_wine_dir = fakebin("winrun-nowine");
    let no_wine = run(&["windows", "run-wine", exe.to_str().unwrap()], &[("PATH", no_wine_dir.to_str().unwrap())]);
    assert_eq!(no_wine.code, 1, "stdout:\n{}\nstderr:\n{}", no_wine.stdout, no_wine.stderr);
    assert!(no_wine.stderr.contains("wine not found"), "stderr: {}", no_wine.stderr);
}

#[test]
fn linux_vm_flow() {
    let fb = fakebin("vm");
    write_script(&fb.join("qemu-img"), FAKE_QEMU_IMG);
    write_script(&fb.join("qemu-system-x86_64"), FAKE_QEMU_SYSTEM);
    let path = path_with(&fb);
    let base = tmpdir("vm");
    let vms = base.join("vms");
    let iso = base.join("installer.iso");
    fs::write(&iso, b"iso").unwrap();
    let log = base.join("fake.log");
    let vms_env = vms.to_str().unwrap().to_string();
    let log_env = log.to_str().unwrap().to_string();
    let envs = [("PATH", path.as_str()), ("PLATFORM_DEV_VM_DIR", vms_env.as_str()), ("FAKE_LOG", log_env.as_str())];

    let list = run(&["linux", "vm", "list", "--json"], &envs);
    assert_eq!(list.code, 0, "stderr: {}", list.stderr);
    let v = parse_json(&list);
    assert_eq!(v["vms"], serde_json::json!([]));
    assert!(v["kvm"].is_boolean());
    assert!(v["tools"]["qemu_img"].as_str().unwrap().ends_with("qemu-img"));

    let dry = run(
        &["linux", "vm", "create", "--name", "testvm", "--iso", iso.to_str().unwrap(), "--disk-gb", "8", "--dry-run"],
        &envs,
    );
    assert_eq!(dry.code, 0, "stderr: {}", dry.stderr);
    assert!(dry.stdout.contains("qemu-img create -f qcow2"), "stdout:\n{}", dry.stdout);
    assert!(dry.stdout.contains("testvm.qcow2"), "stdout:\n{}", dry.stdout);
    assert!(dry.stdout.contains(" 8G"), "stdout:\n{}", dry.stdout);
    assert!(!vms.join("testvm.qcow2").exists());

    let create =
        run(&["linux", "vm", "create", "--name", "testvm", "--iso", iso.to_str().unwrap(), "--disk-gb", "8"], &envs);
    assert_eq!(create.code, 0, "stderr: {}", create.stderr);
    assert!(create.stdout.contains("created"), "stdout:\n{}", create.stdout);
    assert!(vms.join("testvm.qcow2").is_file(), "fake qemu-img should have created the disk");
    assert!(log_text(&log).contains("qemu-img create -f qcow2"), "log:\n{}", log_text(&log));

    let again = run(&["linux", "vm", "create", "--name", "testvm", "--iso", iso.to_str().unwrap()], &envs);
    assert_eq!(again.code, 1);
    assert!(again.stderr.contains("refusing to overwrite"), "stderr: {}", again.stderr);

    let run_dry = run(&["linux", "vm", "run", "--name", "testvm", "--dry-run"], &envs);
    assert_eq!(run_dry.code, 0, "stderr: {}", run_dry.stderr);
    for want in ["-name testvm", "-drive file=", "testvm.qcow2", "-display gtk"] {
        assert!(run_dry.stdout.contains(want), "missing {want}:\n{}", run_dry.stdout);
    }

    let run_iso = run(
        &["linux", "vm", "run", "--name", "testvm", "--iso", iso.to_str().unwrap(), "--display", "none", "--dry-run"],
        &envs,
    );
    assert_eq!(run_iso.code, 0, "stderr: {}", run_iso.stderr);
    assert!(run_iso.stdout.contains("-cdrom"), "stdout:\n{}", run_iso.stdout);
    assert!(run_iso.stdout.contains("-display none"), "stdout:\n{}", run_iso.stdout);

    let missing = run(&["linux", "vm", "run", "--name", "ghost", "--dry-run"], &envs);
    assert_eq!(missing.code, 1);
    assert!(missing.stderr.contains("no disk for VM"), "stderr: {}", missing.stderr);

    let bad_name =
        run(&["linux", "vm", "create", "--name", "../escape", "--iso", iso.to_str().unwrap(), "--dry-run"], &envs);
    assert_eq!(bad_name.code, 2);
    assert!(bad_name.stderr.contains("invalid VM name"), "stderr: {}", bad_name.stderr);

    let check = run(&["linux", "vm", "check", "--json"], &envs);
    assert_eq!(check.code, 0);
    let v = parse_json(&check);
    assert!(v["qemu_system"].as_str().unwrap().ends_with("qemu-system-x86_64"));
    assert!(v["kvm"].is_boolean());

    let human = run(&["linux", "vm", "list"], &envs);
    assert_eq!(human.code, 0);
    assert!(human.stdout.contains("vm dir:"), "stdout:\n{}", human.stdout);
    assert!(human.stdout.contains("testvm"), "stdout:\n{}", human.stdout);
}

#[test]
fn windows_vm_lifecycle() {
    let fb = fakebin("winvm");
    write_script(&fb.join("qemu-img"), FAKE_QEMU_IMG_VM);
    write_script(&fb.join("qemu-system-x86_64"), FAKE_QEMU_SYSTEM_VM);
    let path = path_with(&fb);
    let base = tmpdir("winvm");
    let root = base.join("vms");
    let base_img = base.join("base.qcow2");
    fs::write(&base_img, b"baseqcow").unwrap();
    let iso = base.join("win.iso");
    fs::write(&iso, b"iso").unwrap();
    let share = base.join("share");
    fs::create_dir_all(&share).unwrap();
    let log = base.join("fake.log");
    let root_s = root.to_str().unwrap().to_string();
    let log_s = log.to_str().unwrap().to_string();
    let envs =
        [("PATH", path.as_str()), ("PLATFORM_DEV_WINDOWS_VM_DIR", root_s.as_str()), ("FAKE_LOG", log_s.as_str())];

    // dry-run creates nothing
    let dry =
        run(&["windows", "vm", "create", "--name", "dry", "--qcow2", base_img.to_str().unwrap(), "--dry-run"], &envs);
    assert_eq!(dry.code, 0, "stderr: {}", dry.stderr);
    assert!(dry.stdout.contains("-b "), "stdout:\n{}", dry.stdout);
    assert!(!root.join("dry").exists());

    // overlay on an existing qcow2: base untouched, metadata written
    let create = run(
        &[
            "windows",
            "vm",
            "create",
            "--name",
            "win",
            "--qcow2",
            base_img.to_str().unwrap(),
            "--mem",
            "4G",
            "--cpus",
            "4",
            "--disk",
            "40G",
            "--disk-bus",
            "ide",
            "--vnc-port",
            "5905",
        ],
        &envs,
    );
    assert_eq!(create.code, 0, "stderr: {}\nstdout: {}", create.stderr, create.stdout);
    assert!(create.stdout.contains("overlay"), "stdout:\n{}", create.stdout);
    assert_eq!(fs::read(&base_img).unwrap(), b"baseqcow", "base image must stay untouched");
    assert!(root.join("win/win.qcow2").is_file());
    let meta: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("win/win.json")).unwrap()).unwrap();
    assert_eq!(meta["name"], "win");
    assert_eq!(meta["kind"], "windows");
    assert_eq!(meta["base"], fs::canonicalize(&base_img).unwrap().to_str().unwrap());
    assert_eq!(meta["mem_mb"], 4096);
    assert_eq!(meta["cpus"], 4);
    assert_eq!(meta["disk_gb"], 40);
    assert_eq!(meta["disk_bus"], "ide");
    assert_eq!(meta["vnc_port"], 5905);
    assert_eq!(meta["display"], "vnc");
    assert!(log_text(&log).contains("qemu-img create -f qcow2 -b"), "log:\n{}", log_text(&log));

    let again = run(&["windows", "vm", "create", "--name", "win", "--qcow2", base_img.to_str().unwrap()], &envs);
    assert_eq!(again.code, 1);
    assert!(again.stderr.contains("refusing to overwrite"), "stderr: {}", again.stderr);

    let both = run(
        &[
            "windows",
            "vm",
            "create",
            "--name",
            "both",
            "--iso",
            iso.to_str().unwrap(),
            "--qcow2",
            base_img.to_str().unwrap(),
        ],
        &envs,
    );
    assert_eq!(both.code, 2);

    let create_iso =
        run(&["windows", "vm", "create", "--name", "iso-vm", "--iso", iso.to_str().unwrap(), "--disk", "20G"], &envs);
    assert_eq!(create_iso.code, 0, "stderr: {}", create_iso.stderr);
    let iso_meta: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("iso-vm/iso-vm.json")).unwrap()).unwrap();
    assert_eq!(iso_meta["iso"], iso.to_str().unwrap());
    assert_eq!(iso_meta["disk_bus"], "virtio");

    let list = run(&["windows", "vm", "list", "--json"], &envs);
    assert_eq!(list.code, 0, "stderr: {}", list.stderr);
    let v = parse_json(&list);
    assert_eq!(v["vms"].as_array().unwrap().len(), 2);
    assert_eq!(v["vms"][0]["name"], "iso-vm");
    assert_eq!(v["vms"][1]["name"], "win");
    assert_eq!(v["vms"][1]["running"], false);
    assert!(v["vms"][1]["pid"].is_null());

    let run_dry = run(&["windows", "vm", "run", "--name", "win", "--headless", "--port", "13389", "--dry-run"], &envs);
    assert_eq!(run_dry.code, 0, "stderr: {}", run_dry.stderr);
    for want in [
        "-machine q35",
        "-accel ",
        "-drive file=",
        "if=none,id=disk0,format=qcow2",
        "-device ide-hd,drive=disk0,bus=ide.0",
        "-netdev user,id=net0,hostfwd=tcp:127.0.0.1:13389-:3389",
        "-device e1000e,netdev=net0",
        "-device qemu-xhci",
        "-audiodev none,id=snd0",
        "-display none -vnc 127.0.0.1:5",
        "-qmp unix:",
    ] {
        assert!(run_dry.stdout.contains(want), "missing `{want}` in:\n{}", run_dry.stdout);
    }

    let share_res = run(&["windows", "vm", "share", "--name", "win", "--dir", share.to_str().unwrap()], &envs);
    assert_eq!(share_res.code, 0, "stderr: {}", share_res.stderr);
    assert!(share_res.stdout.contains("-virtfs local,path="), "stdout:\n{}", share_res.stdout);
    assert!(share_res.stdout.contains("mount_tag=share"), "stdout:\n{}", share_res.stdout);
    assert!(share_res.stdout.contains("10.0.2.4"), "stdout:\n{}", share_res.stdout);
    let meta2: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("win/win.json")).unwrap()).unwrap();
    assert_eq!(meta2["share_dir"], fs::canonicalize(&share).unwrap().to_str().unwrap());

    // start detached fake qemu, check running state, stop with SIGKILL
    let started = run(&["windows", "vm", "run", "--name", "win", "--headless"], &envs);
    assert_eq!(started.code, 0, "stderr: {}\nstdout: {}", started.stderr, started.stdout);
    assert!(started.stdout.contains("started VM 'win'"), "stdout:\n{}", started.stdout);
    assert!(root.join("win/qemu.pid").is_file());
    assert!(log_text(&log).contains("-virtfs local,path="), "run log:\n{}", log_text(&log));
    assert!(log_text(&root.join("win/qemu.log")).contains("--- start"), "qemu log missing");

    let again_run = run(&["windows", "vm", "run", "--name", "win", "--headless"], &envs);
    assert_eq!(again_run.code, 1);
    assert!(again_run.stderr.contains("already running"), "stderr: {}", again_run.stderr);

    let list_running = run(&["windows", "vm", "list", "--json"], &envs);
    let v = parse_json(&list_running);
    let win = v["vms"].as_array().unwrap().iter().find(|x| x["name"] == "win").unwrap();
    assert_eq!(win["running"], true);
    assert!(win["pid"].as_u64().unwrap() > 0);

    // no qmp listener behind the fake qemu: screenshot fails honestly
    let shot =
        run(&["windows", "vm", "screenshot", "--name", "win", "--out", base.join("shot.png").to_str().unwrap()], &envs);
    assert_eq!(shot.code, 1);
    assert!(shot.stderr.contains("QMP"), "stderr: {}", shot.stderr);

    let no_agent = run(&["windows", "vm", "exec", "--name", "win", "--exe", "C:\\app.exe"], &envs);
    assert_eq!(no_agent.code, 1);
    assert!(no_agent.stderr.contains("not available without guest agent"), "stderr: {}", no_agent.stderr);
    let no_agent_smoke = run(&["windows", "vm", "smoke-test", "--name", "win", "--exe", "C:\\app.exe"], &envs);
    assert_eq!(no_agent_smoke.code, 1);
    assert!(no_agent_smoke.stderr.contains("not available without guest agent"));

    let stop = run(&["windows", "vm", "stop", "--name", "win", "--force"], &envs);
    assert_eq!(stop.code, 0, "stderr: {}", stop.stderr);
    assert!(stop.stdout.contains("SIGKILL"), "stdout:\n{}", stop.stdout);
    assert!(!root.join("win/qemu.pid").exists());
    let stop_again = run(&["windows", "vm", "stop", "--name", "win"], &envs);
    assert_eq!(stop_again.code, 0);
    assert!(stop_again.stdout.contains("not running"));

    let shot_stopped =
        run(&["windows", "vm", "screenshot", "--name", "win", "--out", base.join("shot.png").to_str().unwrap()], &envs);
    assert_eq!(shot_stopped.code, 1);
    assert!(shot_stopped.stderr.contains("not running"), "stderr: {}", shot_stopped.stderr);

    let human = run(&["windows", "vm", "list"], &envs);
    assert_eq!(human.code, 0);
    assert!(human.stdout.contains("win"), "stdout:\n{}", human.stdout);
    assert!(human.stdout.contains("stopped"), "stdout:\n{}", human.stdout);
}

#[test]
fn apple_vm_and_cross() {
    let fb = fakebin("macvm");
    write_script(&fb.join("qemu-img"), FAKE_QEMU_IMG_VM);
    write_script(&fb.join("qemu-system-x86_64"), FAKE_QEMU_SYSTEM);
    let path = path_with(&fb);
    let base = tmpdir("macvm");
    let root = base.join("macosvms");
    let image = base.join("BaseSystem.qcow2");
    fs::write(&image, b"apple-image").unwrap();
    let opencore = base.join("OpenCore.qcow2");
    fs::write(&opencore, b"opencore").unwrap();
    let ovmf_code = base.join("OVMF_CODE_4M.fd");
    fs::write(&ovmf_code, b"code").unwrap();
    let ovmf_vars = base.join("OVMF_VARS_4M.fd");
    fs::write(&ovmf_vars, b"vars").unwrap();
    let log = base.join("fake.log");
    let root_s = root.to_str().unwrap().to_string();
    let log_s = log.to_str().unwrap().to_string();
    let envs = [
        ("PATH", path.as_str()),
        ("PLATFORM_DEV_MACOS_VM_DIR", root_s.as_str()),
        ("PLATFORM_DEV_OSK", ""),
        ("FAKE_LOG", log_s.as_str()),
    ];

    let create = run(
        &[
            "apple",
            "vm",
            "create",
            "--name",
            "mac",
            "--image",
            image.to_str().unwrap(),
            "--opencore",
            opencore.to_str().unwrap(),
            "--ovmf-code",
            ovmf_code.to_str().unwrap(),
            "--ovmf-vars",
            ovmf_vars.to_str().unwrap(),
            "--mem",
            "8G",
            "--disk",
            "64G",
        ],
        &envs,
    );
    assert_eq!(create.code, 0, "stderr: {}\nstdout: {}", create.stderr, create.stdout);
    assert!(create.stdout.contains("created macOS VM 'mac'"), "stdout:\n{}", create.stdout);
    assert!(create.stdout.contains("licensed by Apple"), "stdout:\n{}", create.stdout);
    assert!(root.join("mac/mac.qcow2").is_file());
    assert_eq!(fs::read(root.join("mac/OVMF_VARS.fd")).unwrap(), b"vars");
    let meta: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("mac/mac.json")).unwrap()).unwrap();
    assert_eq!(meta["kind"], "macos");
    assert_eq!(meta["mem_mb"], 8192);
    assert_eq!(meta["opencore"], opencore.to_str().unwrap());
    assert_eq!(meta["installer_image"], image.to_str().unwrap());

    let again = run(&["apple", "vm", "create", "--name", "mac", "--image", image.to_str().unwrap()], &envs);
    assert_eq!(again.code, 1);
    assert!(again.stderr.contains("refusing to overwrite"));

    let list = run(&["apple", "vm", "list", "--json"], &envs);
    assert_eq!(list.code, 0, "stderr: {}", list.stderr);
    let v = parse_json(&list);
    assert_eq!(v["vms"].as_array().unwrap().len(), 1);
    assert_eq!(v["vms"][0]["name"], "mac");
    assert_eq!(v["vms"][0]["running"], false);

    let no_osk = run(&["apple", "vm", "run", "--name", "mac", "--dry-run"], &envs);
    assert_eq!(no_osk.code, 1);
    assert!(no_osk.stderr.contains("OSK string required"), "stderr: {}", no_osk.stderr);

    let dry = run(&["apple", "vm", "run", "--name", "mac", "--dry-run", "--install", "--osk", "TESTOSK"], &envs);
    assert_eq!(dry.code, 0, "stderr: {}\nstdout: {}", dry.stderr, dry.stdout);
    for want in [
        "-machine q35",
        "-accel kvm",
        "-cpu Penryn,kvm=on,vendor=GenuineIntel",
        "-device isa-applesmc,osk=TESTOSK",
        "-drive if=pflash,format=raw,readonly=on,file=",
        "-drive if=none,id=opencore,format=qcow2,file=",
        "-device ide-hd,bus=ide.0,drive=opencore",
        "if=none,id=disk0,format=qcow2",
        "-netdev user,id=net0",
        "-vnc 127.0.0.1:1",
        "-qmp unix:",
        "licensed by Apple",
    ] {
        assert!(dry.stdout.contains(want), "missing `{want}` in:\n{}", dry.stdout);
    }
    assert!(dry.stdout.contains("id=install"), "installer drive missing:\n{}", dry.stdout);

    // VM without OpenCore: create works, run reports it honestly.
    let no_oc = run(
        &[
            "apple",
            "vm",
            "create",
            "--name",
            "mac2",
            "--image",
            image.to_str().unwrap(),
            "--ovmf-code",
            ovmf_code.to_str().unwrap(),
            "--ovmf-vars",
            ovmf_vars.to_str().unwrap(),
        ],
        &envs,
    );
    assert_eq!(no_oc.code, 0, "stderr: {}", no_oc.stderr);
    let run_no_oc = run(&["apple", "vm", "run", "--name", "mac2", "--dry-run", "--osk", "X"], &envs);
    assert_eq!(run_no_oc.code, 1);
    assert!(run_no_oc.stderr.contains("OpenCore image required"), "stderr: {}", run_no_oc.stderr);

    let stop = run(&["apple", "vm", "stop", "--name", "mac2"], &envs);
    assert_eq!(stop.code, 0);
    assert!(stop.stdout.contains("not running"));

    // osxcross dry-run
    let osx = base.join("osxcross");
    write_script(&osx.join("bin/o64-clang"), "#!/bin/sh\nexit 0\n");
    write_script(&osx.join("bin/o64-clang++"), "#!/bin/sh\nexit 0\n");
    fs::create_dir_all(osx.join("SDK/MacOSX14.0.sdk")).unwrap();
    let proj = base.join("proj");
    fs::create_dir_all(&proj).unwrap();
    let cross = run(
        &[
            "apple",
            "cross",
            "--dir",
            proj.to_str().unwrap(),
            "--osxcross",
            osx.to_str().unwrap(),
            "--release",
            "--dry-run",
        ],
        &envs,
    );
    assert_eq!(cross.code, 0, "stderr: {}\nstdout: {}", cross.stderr, cross.stdout);
    assert!(cross.stdout.contains("CC_x86_64_apple_darwin="), "stdout:\n{}", cross.stdout);
    assert!(cross.stdout.contains("o64-clang"), "stdout:\n{}", cross.stdout);
    assert!(cross.stdout.contains("cargo build --target x86_64-apple-darwin --release"), "stdout:\n{}", cross.stdout);

    // missing osxcross is an honest error
    let empty_home = base.join("empty-home");
    fs::create_dir_all(&empty_home).unwrap();
    let home_s = empty_home.to_str().unwrap().to_string();
    let missing = run(
        &["apple", "cross", "--dir", proj.to_str().unwrap(), "--dry-run"],
        &[("PATH", path.as_str()), ("OSXCROSS_ROOT", ""), ("OSXCROSS", ""), ("HOME", home_s.as_str())],
    );
    assert_eq!(missing.code, 1);
    assert!(missing.stderr.contains("osxcross not found"), "stderr: {}", missing.stderr);
}

#[test]
fn linux_container_flow() {
    let fb = fakebin("container");
    write_script(&fb.join("docker"), FAKE_DOCKER);
    let path = path_with(&fb);
    let base = tmpdir("container");
    let log = base.join("fake.log");
    let log_s = log.to_str().unwrap().to_string();
    let envs = [("PATH", path.as_str()), ("FAKE_LOG", log_s.as_str())];

    let cmd_run = run(&["linux", "container", "run", "--image", "ubuntu:24.04", "--cmd", "uname -a"], &envs);
    assert_eq!(cmd_run.code, 0, "stderr: {}", cmd_run.stderr);
    assert!(log_text(&log).contains("docker run --rm ubuntu:24.04 uname -a"), "log:\n{}", log_text(&log));

    let argv_run =
        run(&["linux", "container", "run", "--image", "alpine:3.20", "--name", "sandbox", "--", "uname", "-a"], &envs);
    assert_eq!(argv_run.code, 0, "stderr: {}", argv_run.stderr);
    assert!(log_text(&log).contains("docker run --rm --name sandbox alpine:3.20 uname -a"), "log:\n{}", log_text(&log));

    let list_json = run(&["linux", "container", "list", "--json"], &envs);
    assert_eq!(list_json.code, 0, "stderr: {}", list_json.stderr);
    let v = parse_json(&list_json);
    assert_eq!(v["containers"][0]["Names"], "sandbox");
    assert!(log_text(&log).contains("docker ps -a --format {{json .}}"), "log:\n{}", log_text(&log));

    let list = run(&["linux", "container", "list"], &envs);
    assert_eq!(list.code, 0, "stderr: {}", list.stderr);
    assert!(log_text(&log).contains("docker ps -a --format table"), "log:\n{}", log_text(&log));

    let stop = run(&["linux", "container", "stop", "--name", "sandbox"], &envs);
    assert_eq!(stop.code, 0, "stderr: {}", stop.stderr);
    assert!(log_text(&log).contains("docker stop sandbox"), "log:\n{}", log_text(&log));

    let bad = run(&["linux", "container", "run", "--image=-evil"], &envs);
    assert_eq!(bad.code, 2, "stderr: {}", bad.stderr);

    let check = run(&["linux", "vm", "check", "--json"], &envs);
    assert_eq!(check.code, 0, "stderr: {}", check.stderr);
    let v = parse_json(&check);
    assert!(v["docker"].as_str().unwrap().ends_with("docker"));
    assert_eq!(v["docker_server"], "29.1.3");
}

#[test]
fn skill_print_matches_shipped_skills() {
    for p in ["android", "apple", "windows", "linux", "all-hardware-release"] {
        let out = run(&["skill", "print", p], &[]);
        assert_eq!(out.code, 0, "skill print {p}: {}", out.stderr);
        assert!(out.stdout.starts_with("---\n"), "missing frontmatter for {p}");
        assert!(out.stdout.contains(&format!("name: platform-dev-{p}")), "wrong skill name for {p}");
        assert!(out.stdout.contains("platform-dev "), "skill {p} must point at the CLI");
        assert!(out.stdout.contains("platform-dev"), "skill {p} must point at the CLI");
    }
    let alias = run(&["skill", "print", "ios"], &[]);
    assert_eq!(alias.code, 0);
    assert!(alias.stdout.contains("name: platform-dev-apple"));
    let hw_alias = run(&["skill", "print", "all-hardware"], &[]);
    assert_eq!(hw_alias.code, 0);
    assert!(hw_alias.stdout.contains("name: platform-dev-all-hardware-release"));

    let list = run(&["skill", "list", "--json"], &[]);
    assert_eq!(list.code, 0);
    let v = parse_json(&list);
    assert_eq!(v.as_array().unwrap().len(), 5);
    let human = run(&["skill", "list"], &[]);
    assert!(human.stdout.contains("android"));
    assert!(human.stdout.contains("windows"));
    assert!(human.stdout.contains("all-hardware-release"), "stdout:\n{}", human.stdout);

    let unknown = run(&["skill", "print", "plan9"], &[]);
    assert_eq!(unknown.code, 2);
    assert!(unknown.stderr.contains("unknown platform"), "stderr: {}", unknown.stderr);
    assert!(unknown.stderr.contains("android"));
    assert!(unknown.stderr.contains("linux"));
    assert!(unknown.stderr.contains("all-hardware-release"), "stderr: {}", unknown.stderr);
}

#[test]
fn skill_install_writes_five_skills_and_is_idempotent() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = tmpdir("skill-install");
    let root_s = root.to_str().unwrap().to_string();
    let envs = [("SKILLS_DIR", root_s.as_str())];

    let dry = run(&["skill", "install", "--dry-run"], &envs);
    assert_eq!(dry.code, 0, "stderr: {}", dry.stderr);
    assert!(dry.stdout.contains("would install:"), "stdout:\n{}", dry.stdout);
    assert!(!root.join("android/SKILL.md").exists(), "dry-run must not write");

    let all = run(&["skill", "install", "--json"], &envs);
    assert_eq!(all.code, 0, "stderr: {}", all.stderr);
    let v = parse_json(&all);
    let rows = v.as_array().unwrap();
    assert_eq!(rows.len(), 5);
    for row in rows {
        let p = row["platform"].as_str().unwrap();
        let dest = root.join(p).join("SKILL.md");
        let on_disk = fs::read_to_string(&dest).unwrap_or_else(|e| panic!("{}: {e}", dest.display()));
        let src = fs::read_to_string(repo.join("skills").join(p).join("SKILL.md")).unwrap();
        assert_eq!(on_disk, src, "{p} installed bytes differ from the repo");
        assert_eq!(row["status"], "installed");
    }
    let hw = fs::read_to_string(root.join("all-hardware-release/SKILL.md")).unwrap();
    assert!(hw.contains("name: platform-dev-all-hardware-release"));
    assert!(hw.contains("windows-11-arm"));
    assert!(hw.contains("xcrun simctl boot"));

    let again = run(&["skill", "install"], &envs);
    assert_eq!(again.code, 0, "stderr: {}", again.stderr);
    assert!(!again.stdout.contains("installed:"), "second run should be unchanged:\n{}", again.stdout);
    assert_eq!(again.stdout.matches("unchanged:").count(), 5, "stdout:\n{}", again.stdout);

    let one_root = tmpdir("skill-install-one");
    let one = run(&["skill", "install", "all-hardware", "--json"], &[("SKILLS_DIR", one_root.to_str().unwrap())]);
    assert_eq!(one.code, 0, "stderr: {}", one.stderr);
    let v = parse_json(&one);
    assert_eq!(v.as_array().unwrap().len(), 1);
    assert!(one_root.join("all-hardware-release/SKILL.md").is_file());
    assert!(!one_root.join("android/SKILL.md").exists());

    let unknown = run(&["skill", "install", "plan9"], &envs);
    assert_eq!(unknown.code, 2);
    assert!(unknown.stderr.contains("unknown platform"), "stderr: {}", unknown.stderr);
}

#[test]
fn shipped_skills_match_repo_files() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for p in ["android", "apple", "windows", "linux", "all-hardware-release"] {
        let path = repo.join("skills").join(p).join("SKILL.md");
        let on_disk = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let printed = run(&["skill", "print", p], &[]).stdout;
        assert_eq!(on_disk, printed, "skills/{p}/SKILL.md differs from `skill print {p}`");
    }
}

const FAKE_PHONE_ADB: &str = r#"#!/bin/sh
printf 'adb %s\n' "$*" >> "${FAKE_LOG:-/dev/null}"
if [ "$1" = "-s" ]; then shift 2; fi
case "$1" in
  devices)
    echo "List of devices attached"
    if [ "${FAKE_EMPTY:-0}" = "1" ]; then exit 0; fi
    echo "340YC20G9L0FH5         device usb:4-2.4 product:panther model:Quest_3S device:panther transport_id:5"
    echo "R5CY425BGGX            device usb:5-2.2 product:pa3qcsx model:SM_S938W device:pa3q transport_id:6"
    ;;
  reverse)
    if [ "$2" = "--list" ]; then echo "host-6 tcp:9120 tcp:9120"; fi
    ;;
  shell)
    if [ "$2" = "monkey" ]; then echo "Events injected: 1"; else echo "shell $*"; fi
    ;;
  exec-out)
    printf '\211PNG\r\n\032\nfakedata'
    ;;
  logcat)
    echo "12-18 10:00:00.000  1000  1000 I Lobotomy Labs: fake phone log line"
    ;;
  install)
    echo "Success"
    ;;
  pair)
    echo "Successfully paired to $2 [guid=adb-test]"
    ;;
  connect)
    echo "connected to $2"
    ;;
esac
exit "${FAKE_ADB_EXIT:-0}"
"#;

const FAKE_PHONE_SCRCPY: &str = r#"#!/bin/sh
printf 'scrcpy %s\n' "$*" >> "${FAKE_LOG:-/dev/null}"
if [ "$1" = "--version" ]; then
  echo "${FAKE_SCRCPY_VERSION:-scrcpy 5.1 <https://github.com/Genymobile/scrcpy>}"
  exit 0
fi
exit 0
"#;

#[test]
fn phone_flow_with_fake_tools() {
    let fb = fakebin("phone");
    write_script(&fb.join("adb"), FAKE_PHONE_ADB);
    write_script(&fb.join("scrcpy"), FAKE_PHONE_SCRCPY);
    let path = path_with(&fb);
    let home = tmpdir("phone-home");
    let base = tmpdir("phone");
    let log = base.join("fake.log");
    let log_s = log.to_str().unwrap().to_string();
    let home_s = home.to_str().unwrap().to_string();
    let sdk_empty = home.join("no-sdk").to_string_lossy().to_string();
    let envs = [
        ("PATH", path.as_str()),
        ("FAKE_LOG", log_s.as_str()),
        ("HOME", home_s.as_str()),
        ("ANDROID_HOME", sdk_empty.as_str()),
        ("ANDROID_SDK_ROOT", sdk_empty.as_str()),
        ("PLATFORM_DEV_ANDROID_SDK", sdk_empty.as_str()),
    ];

    let devices_json = run(&["phone", "devices", "--json"], &envs);
    assert_eq!(devices_json.code, 0, "stderr: {}", devices_json.stderr);
    let v = parse_json(&devices_json);
    assert_eq!(v["default"], "R5CY425BGGX");
    assert_eq!(v["devices"].as_array().unwrap().len(), 2);
    assert!(v["adb"].as_str().unwrap().ends_with("/adb"));

    let devices = run(&["phone", "devices"], &envs);
    assert_eq!(devices.code, 0, "stderr: {}", devices.stderr);
    assert!(devices.stdout.contains("R5CY425BGGX"), "stdout:\n{}", devices.stdout);
    assert!(devices.stdout.contains("*"), "stdout:\n{}", devices.stdout);

    let launch = run(&["phone", "launch"], &envs);
    assert_eq!(launch.code, 0, "stderr: {}", launch.stderr);
    let log_txt = log_text(&log);
    assert!(log_txt.contains("adb -s R5CY425BGGX reverse tcp:9120 tcp:9120"), "log:\n{log_txt}");
    assert!(
        log_txt.contains("adb -s R5CY425BGGX shell monkey -p ai.lobotomy.mobile -c android.intent.category.LAUNCHER 1"),
        "log:\n{log_txt}"
    );
    assert!(
        log_txt.contains("scrcpy -s R5CY425BGGX --window-title Lobotomy Labs Agent (Android) --max-size 1024"),
        "log:\n{log_txt}"
    );

    fs::write(&log, "").unwrap();
    let dry = run(&["phone", "launch", "--app", "com.example.app", "--no-mirror", "--dry-run"], &envs);
    assert_eq!(dry.code, 0, "stderr: {}", dry.stderr);
    assert!(dry.stdout.contains("monkey -p com.example.app"), "stdout:\n{}", dry.stdout);
    let dry_log = log_text(&log);
    assert!(!dry_log.contains("reverse"), "dry-run must not run reverse: {dry_log}");
    assert!(!dry_log.contains("monkey"), "dry-run must not run the app: {dry_log}");
    assert!(!dry_log.contains("scrcpy"), "dry-run must not run scrcpy: {dry_log}");

    fs::write(&log, "").unwrap();
    let mirror = run(&["phone", "mirror", "--serial", "R5CY425BGGX", "--", "--turn-screen-off"], &envs);
    assert_eq!(mirror.code, 0, "stderr: {}", mirror.stderr);
    assert!(
        log_text(&log)
            .contains("scrcpy -s R5CY425BGGX --window-title Lobotomy Labs Agent (Android) --max-size 1024 --turn-screen-off"),
        "log:\n{}",
        log_text(&log)
    );

    let reverse_list = run(&["phone", "reverse", "--list"], &envs);
    assert_eq!(reverse_list.code, 0, "stderr: {}", reverse_list.stderr);
    assert!(reverse_list.stdout.contains("host-6 tcp:9120 tcp:9120"), "stdout:\n{}", reverse_list.stdout);

    let reverse_rm = run(&["phone", "reverse", "--port", "9120", "--remove"], &envs);
    assert_eq!(reverse_rm.code, 0, "stderr: {}", reverse_rm.stderr);
    assert!(log_text(&log).contains("adb -s R5CY425BGGX reverse --remove tcp:9120"), "log:\n{}", log_text(&log));

    let shot = base.join("phone.png");
    let screenshot = run(&["phone", "screenshot", "--out", shot.to_str().unwrap()], &envs);
    assert_eq!(screenshot.code, 0, "stderr: {}", screenshot.stderr);
    let bytes = fs::read(&shot).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");

    let logcat = run(&["phone", "logcat", "--lines", "20", "--tag", "Lobotomy Labs"], &envs);
    assert_eq!(logcat.code, 0, "stderr: {}", logcat.stderr);
    assert!(logcat.stdout.contains("fake phone log line"), "stdout:\n{}", logcat.stdout);
    assert!(log_text(&log).contains("adb -s R5CY425BGGX logcat -d -t 20 -s Lobotomy Labs"), "log:\n{}", log_text(&log));

    let apk = base.join("app.apk");
    fs::write(&apk, b"apk").unwrap();
    let install = run(&["phone", "install-apk", apk.to_str().unwrap()], &envs);
    assert_eq!(install.code, 0, "stderr: {}", install.stderr);
    assert!(log_text(&log).contains("adb -s R5CY425BGGX install -r"), "log:\n{}", log_text(&log));

    let pair = run(&["phone", "wireless-pair", "192.0.2.10:37123", "123456", "--connect", "192.0.2.10:5555"], &envs);
    assert_eq!(pair.code, 0, "stderr: {}", pair.stderr);
    let log_txt = log_text(&log);
    assert!(log_txt.contains("adb pair 192.0.2.10:37123 123456"), "log:\n{log_txt}");
    assert!(log_txt.contains("adb connect 192.0.2.10:5555"), "log:\n{log_txt}");
    assert!(pair.stdout.contains("Successfully paired"), "stdout:\n{}", pair.stdout);
}

#[test]
fn phone_scrcpy_resolution_and_warnings() {
    let fb = fakebin("phone-scrcpy");
    write_script(&fb.join("adb"), FAKE_PHONE_ADB);
    write_script(&fb.join("scrcpy"), FAKE_PHONE_SCRCPY);
    let path = path_with(&fb);
    let home = tmpdir("phone-scrcpy-home");
    let home_s = home.to_str().unwrap().to_string();
    let log = tmpdir("phone-scrcpy-log").join("fake.log");
    let log_s = log.to_str().unwrap().to_string();

    // Old apt scrcpy (1.25) on PATH: run and warn.
    let sdk_empty = home.join("no-sdk").to_string_lossy().to_string();
    let old_envs = [
        ("PATH", path.as_str()),
        ("HOME", home_s.as_str()),
        ("FAKE_LOG", log_s.as_str()),
        ("FAKE_SCRCPY_VERSION", "scrcpy 1.25"),
        ("ANDROID_HOME", sdk_empty.as_str()),
        ("ANDROID_SDK_ROOT", sdk_empty.as_str()),
        ("PLATFORM_DEV_ANDROID_SDK", sdk_empty.as_str()),
    ];
    let old = run(&["phone", "mirror", "--serial", "R5CY425BGGX"], &old_envs);
    assert_eq!(old.code, 0, "stderr: {}", old.stderr);
    assert!(old.stderr.contains("older than 2.x"), "stderr:\n{}", old.stderr);
    assert!(old.stderr.contains("Android 17"), "stderr:\n{}", old.stderr);

    // A 5.1 build in ~/.local/opt/scrcpy wins over PATH.
    let opt = home.join(".local/opt/scrcpy");
    write_script(
        &opt.join("scrcpy"),
        "#!/bin/sh\nprintf 'opt-scrcpy %s\\n' \"$*\" >> \"${FAKE_LOG:-/dev/null}\"\nif [ \"$1\" = \"--version\" ]; then echo 'scrcpy 5.1 <x>'; fi\nexit 0\n",
    );
    let new_envs = [
        ("PATH", path.as_str()),
        ("HOME", home_s.as_str()),
        ("FAKE_LOG", log_s.as_str()),
        ("ANDROID_HOME", sdk_empty.as_str()),
        ("ANDROID_SDK_ROOT", sdk_empty.as_str()),
        ("PLATFORM_DEV_ANDROID_SDK", sdk_empty.as_str()),
    ];
    let new = run(&["phone", "mirror", "--serial", "R5CY425BGGX", "--dry-run"], &new_envs);
    assert_eq!(new.code, 0, "stderr: {}", new.stderr);
    assert!(new.stdout.contains(".local/opt/scrcpy/scrcpy"), "stdout:\n{}", new.stdout);
    assert!(!new.stderr.contains("older than 2.x"), "stderr:\n{}", new.stderr);

    // No device attached: launch fails honestly.
    let empty_envs = [
        ("PATH", path.as_str()),
        ("HOME", home_s.as_str()),
        ("FAKE_LOG", log_s.as_str()),
        ("FAKE_EMPTY", "1"),
        ("ANDROID_HOME", sdk_empty.as_str()),
        ("ANDROID_SDK_ROOT", sdk_empty.as_str()),
        ("PLATFORM_DEV_ANDROID_SDK", sdk_empty.as_str()),
    ];
    let none = run(&["phone", "launch"], &empty_envs);
    assert_eq!(none.code, 1);
    assert!(none.stderr.contains("no usable phone attached"), "stderr:\n{}", none.stderr);
}
