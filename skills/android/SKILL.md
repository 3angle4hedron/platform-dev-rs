---
name: platform-dev-android
description: Develop, build and emulate Android apps with adb, AVDs, NDK, Gradle, scrcpy and phone mirroring.
version: 0.4.0
author: platform-dev-rs contributors
license: MIT
platforms: [linux, macos]
metadata:
  lobotomy:
    tags: [android, adb, emulator, avd, ndk, gradle, rust, scrcpy, phone, mirror]
    related_skills: [rust-android-apk, platform-dev-apple, platform-dev-linux, platform-dev-all-hardware-release, lobotomy-phone-setup]
prerequisites:
  commands: [platform-dev]
---

# Android Dev and Emulation

`platform-dev android ...` wraps the Android SDK tools (`adb`, `emulator`, `avdmanager`, `sdkmanager`)
with fixed argv and JSON output. The raw commands are shown too, so the workflow works with or
without the CLI. Install the CLI with `sh install.sh` from `platform-dev-rs` (binary goes to
`~/.local/bin/platform-dev`).

## Quick start

```sh
platform-dev doctor                          # what is installed: adb, emulator, NDK, images, AVDs
platform-dev targets                         # per-platform status on this host
platform-dev android list-avds               # emulator -list-avds
platform-dev android boot pixel --headless --wait 180
platform-dev android devices
platform-dev android install app/build/outputs/apk/debug/app-debug.apk --serial emulator-5554
platform-dev android logcat --serial emulator-5554 --lines 200 --tag ActivityManager
platform-dev android shot --serial emulator-5554 --out /tmp/shot.png
platform-dev android shell --serial emulator-5554 getprop ro.build.version.release
```

## SDK discovery

`platform-dev` resolves the Android SDK root in this order: `--sdk DIR`,
`$PLATFORM_DEV_ANDROID_SDK`, `$ANDROID_HOME`, `$ANDROID_SDK_ROOT`, then `~/Android/Sdk`.

| Tool | Path under the SDK |
|---|---|
| `adb` | `platform-tools/adb` (else `adb` on PATH) |
| `emulator` | `emulator/emulator` (else `emulator` on PATH) |
| `avdmanager`, `sdkmanager` | `cmdline-tools/latest/bin/` (then other versions, `tools/bin/`, PATH) |
| NDK | `ndk/<newest version>` |
| Build tools | `build-tools/<newest version>` |
| Platforms | `platforms/android-<api>` |
| System images | `system-images/<api>/<tag>/<abi>` |

Export `ANDROID_HOME` and `ANDROID_NDK_ROOT` in the same shell as any build tool that looks them up.

## Emulation workflow

1. **Create an AVD** (once):

   ```sh
   sdkmanager "system-images;android-33;google_apis;x86_64"
   avdmanager create avd -n pixel -k "system-images;android-33;google_apis;x86_64" -d pixel_6
   platform-dev android list-avds
   ```

2. **Boot it** — `platform-dev android boot pixel --headless --wait 180` runs
   `emulator -avd pixel -port 5554 -no-snapshot-save -no-window -gpu swiftshader_indirect`
   and polls `adb -s emulator-5554 shell getprop sys.boot_completed` until it returns `1`
   (exit 1 on timeout or early emulator exit; the emulator is killed on timeout).
   Add `--cold` for `-no-snapshot` and `--gpu host` when a desktop GPU is available.

3. **Confirm and use**:

   ```sh
   platform-dev android devices                       # adb devices -l
   platform-dev android install app.apk --serial emulator-5554   # adb -s ... install -r
   platform-dev android shell --serial emulator-5554 pm list packages | grep myapp
   platform-dev android logcat --serial emulator-5554 --lines 300 --tag MyApp
   platform-dev android shot --serial emulator-5554 --out /tmp/shot.png
   ```

4. **Interactive mirroring** (needs a graphical session): `platform-dev android scrcpy --serial emulator-5554`
   or plain `scrcpy -s emulator-5554`. On a headless server use `android shot`.

## Phone workflow (USB + scrcpy)

Use a real Android phone from the desktop — `adb` plus scrcpy 2+:

```sh
platform-dev phone devices                  # marks the default phone (*); USB over wireless, phone over Quest
platform-dev phone launch                   # start ai.lobotomy.mobile, adb reverse :9120, mirror with scrcpy 5.x
platform-dev phone launch --app com.example.app --no-reverse
platform-dev phone mirror --serial R5CY…    # scrcpy -s S --window-title ... --max-size 1024
platform-dev phone reverse --port 9120      # USB fallback so the app reaches the gateway on 127.0.0.1:9120
platform-dev phone screenshot --out /tmp/phone.png
platform-dev phone logcat --lines 300 --tag Lobotomy Labs
platform-dev phone wireless-pair <ip>:<pair-port> <6-digit-code> --connect <ip>:<connect-port>
platform-dev phone install-apk app.apk
```

- `scrcpy` resolution: `$PLATFORM_DEV_SCRCPY`, `~/.local/opt/scrcpy/scrcpy`, then PATH. A version
  below 2.x warns — the apt 1.25 build fails on Android 17 with
  `NoSuchMethodException ... SurfaceControl.createDisplay`; keep scrcpy 5.x in `~/.local/opt/scrcpy`.
- `adb` resolution: SDK `platform-tools/adb`, `~/.local/opt/scrcpy/adb`, then PATH.
- `phone launch` runs `adb reverse tcp:9120 tcp:9120` best-effort before starting the app, so the
  Lobotomy Labs app can reach the gateway at `127.0.0.1:9120` through USB when Wi-Fi/Tailscale is absent.
- `--dry-run` prints the resolved commands without running reverse, launch or scrcpy.

## Host tools and companion sandboxes

- `platform-dev doctor [--json]` reports adb, emulator, avdmanager, sdkmanager, NDK, build-tools,
  platforms, system images, AVDs and scrcpy together with qemu-system/qemu-img, KVM (`/dev/kvm`),
  Docker (binary + daemon version), Wine/mingw and Apple/Xcode availability. `targets` condenses
  that into a per-platform yes/no table.
- For a disposable Linux toolchain/CI sandbox next to the emulator:
  `platform-dev linux container run --image ubuntu:24.04 -- uname -a` (Docker, fixed argv;
  `--cmd "cmd arg"` is quote-split, never shelled). `list`/`stop --name` manage containers.
- If you need a Windows companion target, `platform-dev windows vm run --name win11 --headless`
  drives a QEMU/KVM Windows VM (`create`, `list`, `screenshot`, `stop`, `share`, `exec`); on the
  same host `platform-dev apple vm` orchestrates a macOS QEMU VM only when you supply Apple's
  image, OpenCore and OSK (nothing is downloaded).

## Building

- **Gradle**: `platform-dev android gradle --dir app --release` runs `./gradlew assembleRelease`
  (default task is `assembleDebug`; `--task` overrides). The wrapper must exist and be executable.
- **Rust with cargo-apk**: `cargo apk build --lib` (debug) or `cargo apk build --release --lib`.
- **NDK cross-compile for Rust**:

  ```sh
  eval "$(platform-dev android ndk-env --target aarch64-linux-android --api 26)"
  cargo build --target aarch64-linux-android --release
  ```

  `ndk-env` exports `ANDROID_HOME`, `ANDROID_NDK_ROOT`, `CC_aarch64_linux_android`, `AR_...`,
  `RANLIB_...` and `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER`, pointing at
  `$NDK/toolchains/llvm/prebuilt/<host>/bin/aarch64-linux-android26-clang` (and `llvm-ar`,
  `llvm-ranlib`). Supported targets: `aarch64-linux-android`, `armv7-linux-androideabi`,
  `x86_64-linux-android`, `i686-linux-android`.

## Pitfalls

- **Screenshots**: use `adb exec-out screencap -p > shot.png`, not `adb shell screencap -p`,
  because some adb builds rewrite LF to CRLF and corrupt the PNG. `platform-dev android shot`
  uses `exec-out` and rejects output without the PNG magic bytes.
- **KVM**: x86_64 system images need `/dev/kvm` readable and writable by your user (be in the
  `kvm` group). Without it the emulator exits almost immediately; run the emulator directly to
  read its error, since `android boot` suppresses emulator output.
- **Old adb**: distro `adb` packages can lag behind the SDK. Prefer `$ANDROID_HOME/platform-tools/adb`
  and run `adb kill-server` after replacing the binary.
- **Unauthorized device**: a phone shows `unauthorized` in `adb devices` until the RSA prompt is
  accepted on the device.
- **Emulator ports**: the first emulator uses 5554/5555 (`emulator-5554`); a second needs
  `--port 5556` (serial `emulator-5556`).
- **Stale snapshots**: default boot loads a snapshot; use `-no-snapshot-save` (default in
  `android boot`) or `--cold` when a build must start clean.
- **AVD files**: `~/.android/avd/<name>.ini` points at `<name>.avd/`. `emulator -list-avds`
  reads `~/.android/avd`; `android list-avds` falls back to those `.ini` files when the emulator
  binary is missing.
- **Fresh shell builds**: export `ANDROID_HOME` and `ANDROID_NDK_ROOT` before `cargo apk build`,
  or it fails with "Android SDK is not found" and leaves an old APK on disk that looks current.
- **16 KB page size** (Android 15+ devices): emit
  `cargo:rustc-link-arg-cdylib=-Wl,-z,max-page-size=16384` from `build.rs`, because cargo-apk
  overrides `RUSTFLAGS`. Verify with `llvm-readelf -l` (alignment `0x4000`).
- **DEX helpers**: compile Java with build-tools 36.1.0 `d8 --min-api 26`; build-tools 34.0.0
  fails on javac 21 class files.
- **Phone to PC service**: `adb reverse tcp:8788 tcp:8788` needs no firewall change; the phone
  reaches the PC service on `127.0.0.1:8788`. The Lobotomy Labs gateway falls back the same way with
  `platform-dev phone reverse --port 9120` (or `phone launch`, which does it automatically).
- **scrcpy version**: apt's scrcpy 1.25 breaks on Android 17 (`NoSuchMethodException ...
  SurfaceControl.createDisplay`). Keep a scrcpy 2+ build in `~/.local/opt/scrcpy`; `platform-dev`
  prefers it and warns when a resolved scrcpy is older than 2.x.
- **Two devices attached**: a Quest headset and a phone can both be `device` in `adb devices`.
  `platform-dev phone ...` picks the USB phone over wireless/headset/emulator and marks it `*` in
  `phone devices`; pass `--serial` to override. Never hardcode a personal serial in scripts.

## Verify

```sh
platform-dev android list-avds --json
platform-dev android devices --json
platform-dev phone devices --json
platform-dev phone launch --dry-run
platform-dev doctor --json
adb -s emulator-5554 shell getprop sys.boot_completed    # prints 1 when booted
```

## Related

- `platform-dev skill print linux` for host QEMU and packaging notes.
- `platform-dev skill print apple` for the iOS side of a cross-platform app.
