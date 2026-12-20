---
name: platform-dev-all-hardware-release
description: Ship one Rust release to every platform and verify it on real surfaces.
version: 0.3.0
author: platform-dev-rs contributors
license: MIT
platforms: [linux, macos, windows]
metadata:
  lobotomy:
    tags: [release, ci, github-actions, cross-platform, rust, android, ios, macos, windows, linux, qemu, simulator]
    related_skills: [platform-dev-android, platform-dev-apple, platform-dev-windows, platform-dev-linux]
prerequisites:
  commands: [platform-dev]
---

# All-Hardware Release

One tag ships every platform: a GitHub Actions matrix builds Linux (x86_64, aarch64), Windows
(x64, arm64), macOS (arm64, x86_64), Android (arm64-v8a, x86_64, armeabi-v7a) and iOS (device,
simulator), then a release job aggregates the files and writes `SHA256SUMS.txt`. A build that was
never launched is not verified — run the runtime tests below on the runner or on the nearest real
surface. `platform-dev` supplies the emulator, simulator and VM commands for the same checks
locally.

## Target matrix

| OS | Arch | Rust target triple | Runner label | Build | Artifact |
|---|---|---|---|---|---|
| Linux | x86_64 | `x86_64-unknown-linux-gnu` | `ubuntu-22.04` | `cargo build --release --locked --bin <bin>` | `<app>-<tag>-linux-x86_64.tar.gz` |
| Linux | aarch64 | `aarch64-unknown-linux-gnu` | `ubuntu-22.04-arm` | same, native arm64 runner | `<app>-<tag>-linux-aarch64.tar.gz` |
| Windows | x86_64 | `x86_64-pc-windows-msvc` | `windows-latest` | `cargo build --release --locked --bin <bin>` | `<app>-<tag>-x86_64-windows.exe` + `SHA256SUMS-windows.txt` |
| Windows | aarch64 | `aarch64-pc-windows-msvc` | `windows-11-arm` | same, native Windows on Arm runner | `<app>-<tag>-aarch64-windows.exe` + `SHA256SUMS-windows-arm64.txt` |
| macOS | aarch64 | `aarch64-apple-darwin` | `macos-latest` | `cargo build --release --locked --target <triple>` | `<app>-<tag>-macos-arm64.tar.gz` (`<App>.app`) + `SHA256SUMS-macos-arm64.txt` |
| macOS | x86_64 | `x86_64-apple-darwin` | `macos-latest` | same (matrix) | `<app>-<tag>-macos-x86_64.tar.gz` (`<App>.app`) + `SHA256SUMS-macos-x86_64.txt` |
| Android | arm64-v8a | `aarch64-linux-android` | `ubuntu-22.04` | `cargo apk build --lib --release` | `<app>-<tag>-android-arm64-v8a.apk` |
| Android | x86_64 | `x86_64-linux-android` | `ubuntu-22.04` | `cargo apk build --lib --release --target x86_64-linux-android` | `<app>-<tag>-android-x86_64.apk` |
| Android | armeabi-v7a | `armv7-linux-androideabi` | `ubuntu-22.04` | `cargo apk build --lib --release --target armv7-linux-androideabi` | `<app>-<tag>-android-armeabi-v7a.apk` |
| iOS | arm64 device | `aarch64-apple-ios` | `macos-latest` | `cargo build --release --locked --target <triple>` | `<app>-<tag>-ios-arm64-unsigned.ipa` |
| iOS | arm64 simulator | `aarch64-apple-ios-sim` | `macos-latest` | same | `<app>-<tag>-iossim-arm64.tar.gz` (`<App>.app`) |
| verify | — | — | `ubuntu-latest` | tag equals `Cargo.toml` version, tests | gates every build job (`needs: verify`) |
| release | — | — | `ubuntu-latest` | `download-artifact` + `sha256sum *` | `SHA256SUMS.txt` + `gh release create --latest` |

Runner notes:

- `ubuntu-22.04` (not `ubuntu-latest`) keeps one glibc baseline for both Linux arches; use
  `ubuntu-22.04-arm` for the native arm64 leg and `windows-11-arm` for native Windows on Arm.
  Both arm64 labels are GA and free for public repositories; do not cross-compile ARM64 MSVC on
  `windows-latest` (the x64 image does not guarantee the ARM64 linker/libs).
- Pin your own toolchain step (`rustup`/toolchain action), install native build deps per job
  (X11/Wayland/GTK/OpenGL headers on Linux, Java 17 + Android SDK + NDK on Android).
- Experimental legs (iOS, extra Android ABIs) use `continue-on-error: true` and stay out of
  `release.needs` so they can never block the gated artifacts. Promote them only after the runtime
  check passes.

## Free Apple runner facts (no paid account)

- Public repositories get free macOS runner minutes. No Apple Developer Program ($99/year) is
  needed for any of the following.
- **macOS `.app`**: build the bundle by hand — `Contents/MacOS/<exe>` + `Contents/Info.plist`
  (`CFBundleName`, `CFBundleDisplayName`, `CFBundleExecutable`, `CFBundleIdentifier`,
  `CFBundlePackageType=APPL`, `CFBundleShortVersionString`, `CFBundleVersion`,
  `LSMinimumSystemVersion`, `NSHighResolutionCapable`). Lint with `plutil -lint`, sign ad-hoc with
  `codesign --force --deep --sign - <App>.app`, verify with `codesign --verify --verbose`. arm64
  binaries on Apple Silicon need at least an ad-hoc signature to launch at all. Downloaded copies
  still trip Gatekeeper quarantine (`xattr -d com.apple.quarantine`, or right-click → Open).
- **iOS Simulator `.app`**: no signing identity or provisioning profile is required.
  `xcrun simctl install` takes the simulator build directly. Ad-hoc `codesign --force --sign -`
  is harmless and keeps `codesign -dv` output clean.
- **iOS device `.ipa`**: build unsigned — zip `Payload/<App>.app` into `<app>-ios-arm64-unsigned.ipa`.
  It installs on a device only after re-signing with a real certificate and provisioning profile.
- Paid account is needed only for: device installs, TestFlight, App Store, notarization, and
  Developer ID distribution.

## Building

| Platform | Local build |
|---|---|
| Linux | `cargo build --release --locked --bin <bin>` |
| Windows (cross from Linux) | `platform-dev windows setup-gnu && platform-dev windows cross --release` (`x86_64-pc-windows-gnu`); MSVC crates need the Windows runner or host |
| macOS (cross from Linux) | `platform-dev apple cross --dir . --release` with osxcross + Apple SDK; native: `cargo build --release --locked --target aarch64-apple-darwin` |
| Android | `eval "$(platform-dev android ndk-env --target aarch64-linux-android --api 26)"` then `cargo build --target aarch64-linux-android --release`; APK: `cargo apk build --lib --release` with `ANDROID_HOME` and `ANDROID_NDK_HOME` set |
| iOS | macOS only: `rustup target add aarch64-apple-ios aarch64-apple-ios-sim` then `cargo build --release --locked --target <triple> --bin <bin>` |

Per-target `Cargo.toml` dependencies that make iOS compile:

- `eframe` with `wgpu` (not `glow`) for `target_os = "ios"` — `glutin`/`glow` has no iOS backend.
- `keyring`: desktop features `sync-secret-service, crypto-rust, apple-native, windows-native`;
  iOS is `apple-native` only; exclude it from Android.
- `rfd` (native file dialogs) has no iOS backend — exclude it on iOS and `cfg` the picker to
  return `None` there.
- `windows_subsystem = "windows"` for release Windows builds so a GUI app does not open a console:
  `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`.

## Runtime tests on real surfaces

A build job proves it compiles; these prove it runs. Run them on the runner where cheap, or
locally with `platform-dev`.

### Linux (Xvfb)

```sh
tar -xzf <app>-<tag>-linux-x86_64.tar.gz
ldd <bin> | grep 'not found' && exit 1 || true
xvfb-run -a -s "-screen 0 1280x900x24" ./<bin> > app.log 2>&1 &
sleep 8
pgrep -f "/<bin>" && echo "PASS: process alive"
```

Headless check: process survives 8 s, log has no panic. Screenshot with `import -window root`
(ImageMagick) or the app's own screenshot path. `platform-dev linux container run --image
ubuntu:22.04 -- <smoke>` covers the distro baseline.

### Android (phone, emulator, Quest)

```sh
platform-dev android devices                      # adb devices -l
platform-dev android install <app>-<tag>-android-arm64-v8a.apk
adb shell am start -n <package>/.MainActivity
platform-dev android shot --out out/android.png  # adb exec-out screencap -p
adb logcat -d -t 200 | grep -iE "panic|FATAL|AndroidRuntime" || true
```

- Reinstall with `adb install -r`; CI builds a fresh keystore each run, so uninstall the old
  build first when the signature changes.
- Check **portrait and landscape**: `adb shell settings put system user_rotation 1` (or rotate the
  device), screenshot both, confirm no clipped bottom controls or missing safe-area insets.
- Emulator: `platform-dev android boot <avd> --headless --wait 180` then install the x86_64 APK.
- Quest (VR): `adb devices` shows it once developer mode is on; `adb install -r` works the same.

### Windows (QEMU VM smoke test)

```sh
platform-dev windows vm create --name win11 --qcow2 base-win11.qcow2 --disk-bus ide
platform-dev windows vm run --name win11 --headless --port 13389 --guest-agent
platform-dev windows vm screenshot --name win11 --out out/win.png
platform-dev windows vm exec --name win11 --exe 'C:\share\<app>.exe' -- --version
platform-dev windows vm stop --name win11
```

Be honest about the limits: `exec`/`smoke-test` need `qemu-guest-agent` inside the guest (start
with `--guest-agent`); `share` writes `-virtfs ... mount_tag=share` but Windows has no inbox 9p
client, so use QEMU SMB, WinFsp/VirtIO-FS or a FAT/ISO disk to move the exe in. `--disk-bus ide`
for images without virtio drivers. Wine (`platform-dev windows run-wine app.exe`) is a quick
smoke, not Windows.

### macOS (runner, no Apple account)

```sh
tar -xzf <app>-<tag>-macos-arm64.tar.gz
plutil -lint <App>.app/Contents/Info.plist
codesign --verify --verbose=4 <App>.app
codesign -dv --verbose=4 <App>.app 2>&1 | grep -E "Signature|Identifier|flags"
open -n "$PWD/<App>.app" || <App>.app/Contents/MacOS/<exe> &
sleep 8
pgrep -fl "<App>.app/Contents/MacOS/<exe>"
screencapture -x out/mac.png
```

`open` uses LaunchServices like a double-click; if it leaves no process, run the bundle binary
directly and still assert `pgrep` finds it. Capture unified log (`log show --last 2m --predicate
'process == "<exe>"'`) on failure.

### iOS Simulator (runner, no Apple account)

```sh
UDID=$(xcrun simctl list devices available -j | python3 -c 'import json,sys
d=json.load(sys.stdin)["devices"]
for rt in sorted(d):
  for dev in d[rt]:
    if "iPhone" in dev.get("name","") and dev.get("isAvailable",True):
      print(dev["udid"]); sys.exit(0)')
xcrun simctl boot "$UDID" || true
xcrun simctl bootstatus "$UDID" -b
xcrun simctl install "$UDID" <App>.app
xcrun simctl launch "$UDID" <bundle-id>          # prints pid as last token
sleep 8
xcrun simctl io "$UDID" screenshot out/sim.png
xcrun simctl spawn "$UDID" launchctl list | grep -i <bundle-id>
xcrun simctl shutdown "$UDID" || true
```

Local equivalents: `platform-dev apple sim list|boot|install|launch|screenshot|shutdown` (macOS
only; on Linux they exit 3 with the real reason). A simulator app that is missing from
`launchctl list` and has no live pid after 8 s has crashed — read
`xcrun simctl spawn "$UDID" log show --last 2m`.

## Verification checklist

1. **Tag equals `Cargo.toml`**: `vX.Y.Z` must equal the first `version = "..."` in `Cargo.toml`;
   bump `Cargo.lock` too (a `verify` job checks this before any build).
2. **Tests**: `cargo test --locked --release` (or `--lib`) in the matrix, plus fmt, clippy
   `--all-targets -- -D warnings`, rustdoc `-D warnings`, release build.
3. **Checksums**: download the release assets and run
   `sha256sum -c --ignore-missing SHA256SUMS.txt`; per-job `SHA256SUMS-*.txt` must match their
   files; `install.sh` verifies the prebuilt binary against `SHA256SUMS.txt` before installing.
4. **Real surface**: launch the artifact and keep proof — process alive, screenshot, logcat/log
   free of panics, phone in portrait **and** landscape. Every new version ships verified; a
   matrix that only compiles is a build, not a release.
5. **Stack sync**: if this part lives in the stack, bump the submodule pointer and `submodule_sha`
   in `stack.json`, run `stack-sync apply`, then `stack-sync check` (must exit 0).
6. **Install and report the truth**: `platform-dev --version`, `platform-dev doctor`,
   `platform-dev skill list` (five skills) and `platform-dev skill install`; publish the release
   URL and asset SHAs in the handoff note.

## Pitfalls

- **`glutin`/`glow` has no iOS backend** (39 errors: non-exhaustive `Surface` match, unused type
  param). Select `eframe` → `wgpu` for `target_os = "ios"`; `winit` 0.30 has the iOS backend and
  calls `UIApplicationMain` itself, so no Xcode project is needed for the binary.
- **`rfd` has no iOS backend** (`FilePickerDialogImpl` missing). A desktop-only `rfd` dependency
  block breaks the iOS job — gate it `not(any(target_os = "android", target_os = "ios"))` and
  cfg the picker.
- **`keyring` needs per-target features**: one desktop list (`sync-secret-service, crypto-rust,
  apple-native, windows-native`) works on Linux/macOS/Windows, but iOS only compiles with
  `apple-native`, and Android builds must not pull it.
- **NDK env**: `cargo apk build` fails with "Android SDK is not found" or leaves a stale APK if
  `ANDROID_HOME`/`ANDROID_NDK_HOME` are unset in a fresh shell. Use NDK 27.x; `cargo apk build
  --target <triple>` overrides a single `build_targets` entry, so build extra ABIs as separate
  invocations (a fat APK tied to `build_targets` makes one bad ABI break every ABI). Emit
  `cargo:rustc-link-arg-cdylib=-Wl,-z,max-page-size=16384` from `build.rs` for Android 15+ 16 KB
  pages (cargo-apk overrides `RUSTFLAGS`).
- **Windows console subsystem**: without `windows_subsystem = "windows"` the release exe is
  `PE32+ executable (console)` and opens a console window behind the GUI. Add it in `main.rs`.
- **arm64 runner labels**: `ubuntu-22.04-arm` and `windows-11-arm` are the native labels; there
  is no `windows-latest-arm`. Keep the Linux arm64 job on the same Ubuntu release as x86_64 so
  glibc matches.
- **Exit codes**: `platform-dev` returns `0` ok, `1` runtime failure, `2` usage error, `3` not
  supported on this host (Apple simulator commands on Linux). In CI, treat non-zero as failure and
  do not paper over it with `continue-on-error` unless the job is explicitly experimental.
- **Release gating**: `release.needs` must list every gated job (iOS and extra Android ABIs stay
  out until promoted). `download-artifact` needs `merge-multiple: true` before `sha256sum *`.
- **macOS bundle**: a missing or unparsable `Info.plist` fails `plutil -lint`; ad-hoc signatures
  do not satisfy Gatekeeper for downloaded copies; no notarization without a Developer ID.
- **iOS device `.ipa`** is unsigned: simulator installs work, device installs need re-signing;
  Intel simulator (`x86_64-apple-ios`) is a separate leg not built by default.

## Minimal workflow

```yaml
name: Release
on:
  push:
    tags: ["v*"]
permissions:
  contents: read
jobs:
  verify:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: |
          v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
          test "v$v" = "$GITHUB_REF_NAME" || { echo "tag $GITHUB_REF_NAME != Cargo.toml $v"; exit 1; }
  linux:
    needs: verify
    runs-on: ubuntu-22.04
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo build --release --locked --bin app
      - run: tar -czf "app-${{ github.ref_name }}-linux-x86_64.tar.gz" -C target/release app
      - uses: actions/upload-artifact@v4
        with: { name: linux, path: "app-*.tar.gz" }
  linux-arm64:
    needs: verify
    runs-on: ubuntu-22.04-arm
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo build --release --locked --bin app
      - run: tar -czf "app-${{ github.ref_name }}-linux-aarch64.tar.gz" -C target/release app
      - uses: actions/upload-artifact@v4
        with: { name: linux-arm64, path: "app-*.tar.gz" }
  windows:
    needs: verify
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo build --release --locked --bin app
      - shell: pwsh
        run: |
          $n = "app-${{ github.ref_name }}-x86_64-windows.exe"
          Copy-Item target/release/app.exe $n
          "$((Get-FileHash $n -Algorithm SHA256).Hash.ToLower())  $n" | Set-Content SHA256SUMS-windows.txt
      - uses: actions/upload-artifact@v4
        with: { name: windows, path: ["app-*.exe", "SHA256SUMS-windows.txt"] }
  macos:
    needs: verify
    runs-on: macos-latest
    strategy:
      fail-fast: false
      matrix: { target: [aarch64-apple-darwin, x86_64-apple-darwin] }
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with: { targets: "${{ matrix.target }}" }
      - run: cargo build --release --locked --target ${{ matrix.target }} --bin app
      - run: |
          ARCH=$([ "${{ matrix.target }}" = aarch64-apple-darwin ] && echo arm64 || echo x86_64)
          APP=dist/App.app; rm -rf dist; mkdir -p "$APP/Contents/MacOS"
          cp "target/${{ matrix.target }}/release/app" "$APP/Contents/MacOS/App"
          cat > "$APP/Contents/Info.plist" <<'EOF'
          <?xml version="1.0" encoding="UTF-8"?>
          <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
          <plist version="1.0"><dict>
          <key>CFBundleName</key><string>App</string>
          <key>CFBundleExecutable</key><string>App</string>
          <key>CFBundleIdentifier</key><string>com.example.app</string>
          <key>CFBundlePackageType</key><string>APPL</string>
          <key>CFBundleShortVersionString</key><string>1.0.0</string>
          <key>CFBundleVersion</key><string>1.0.0</string>
          <key>LSMinimumSystemVersion</key><string>11.0</string>
          <key>NSHighResolutionCapable</key><true/>
          </dict></plist>
          EOF
          plutil -lint "$APP/Contents/Info.plist"
          codesign --force --deep --sign - "$APP"
          codesign --verify --verbose "$APP"
          tar -czf "app-${{ github.ref_name }}-macos-$ARCH.tar.gz" -C dist App.app
          shasum -a 256 "app-${{ github.ref_name }}-macos-$ARCH.tar.gz" > "SHA256SUMS-macos-$ARCH.txt"
      - uses: actions/upload-artifact@v4
        with: { name: "macos-${{ matrix.target }}", path: ["*.tar.gz", "SHA256SUMS-macos-*.txt"] }
  android:
    needs: verify
    runs-on: ubuntu-22.04
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-java@v4
        with: { distribution: temurin, java-version: "17" }
      - uses: dtolnay/rust-toolchain@stable
        with: { targets: "aarch64-linux-android,x86_64-linux-android,armv7-linux-androideabi" }
      - run: |
          SDK="${ANDROID_HOME:-$ANDROID_SDK_ROOT}"
          yes | "$SDK/cmdline-tools/latest/bin/sdkmanager" --licenses >/dev/null 2>&1 || true
          "$SDK/cmdline-tools/latest/bin/sdkmanager" "ndk;27.0.12077973" >/dev/null
          echo "ANDROID_NDK_HOME=$SDK/ndk/27.0.12077973" >> "$GITHUB_ENV"
      - run: cargo install cargo-apk --locked
      - run: cargo apk build --lib --release
      - run: |
          mkdir dist
          cp "$(ls target/release/apk/*.apk | head -n 1)" "dist/app-${{ github.ref_name }}-android-arm64-v8a.apk"
      - uses: actions/upload-artifact@v4
        with: { name: android, path: "dist/*.apk" }
  release:
    needs: [linux, linux-arm64, windows, macos, android]
    runs-on: ubuntu-latest
    permissions: { contents: write }
    steps:
      - uses: actions/checkout@v4
      - uses: actions/download-artifact@v4
        with: { path: dist, merge-multiple: true }
      - run: cd dist && sha256sum * > SHA256SUMS.txt && cat SHA256SUMS.txt
      - env: { GH_TOKEN: "${{ github.token }}" }
        run: gh release create "$GITHUB_REF_NAME" dist/* --title "app $GITHUB_REF_NAME" --notes-file RELEASE_NOTES.md --latest
```

The iOS job follows the macOS packaging shape: `Payload/App.app` zipped to `.ipa` for
`aarch64-apple-ios`, `App.app` tarred for `aarch64-apple-ios-sim`, `CFBundleSupportedPlatforms`
`iPhoneOS`/`iPhoneSimulator`, `DTPlatformName` `iphoneos`/`iphonesimulator`,
`MinimumOSVersion`, `UIDeviceFamily`, `UILaunchScreen`, and `UISupportedInterfaceOrientations`.

## Related

- `platform-dev skill print android` — APK builds, AVDs, adb install/logcat/screenshot.
- `platform-dev skill print apple` — simctl, `.app` bundles, codesign, osxcross.
- `platform-dev skill print windows` — GNU cross-build, Wine, QEMU VM lifecycle.
- `platform-dev skill print linux` — Xvfb, QEMU/KVM, containers, packaging.
- `platform-dev skill install` — copy every bundled skill to
  `~/.agents/skills/engineering/platform-dev/<name>/SKILL.md`.
