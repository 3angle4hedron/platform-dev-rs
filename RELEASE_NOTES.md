# platform-dev-rs v0.1.0

One Rust CLI and four Hermes skills for developing and emulating on Android, Apple (iOS/macOS),
Windows and Linux.

## Highlights

- `platform-dev doctor` / `targets` — real tool inventory for all four platforms on this host.
- Android: AVD list and emulator boot with `sys.boot_completed` wait, adb devices / install /
  logcat / PNG screenshot / shell, NDK cross-compile exports, Gradle wrapper runs, scrcpy.
- Apple: Xcode/simctl probe, iOS Simulator control via `xcrun simctl`, truthful exit 3 on Linux
  with the reason, and SwiftUI/Swift/C scaffolding that works on any host.
- Windows: `x86_64-pc-windows-gnu` setup check and install, cargo cross build, Wine run.
- Linux: QEMU/KVM VM helper (`qemu-img create`, `-enable-kvm -cpu host` when `/dev/kvm` works)
  and flatpak/AppImage/systemd inventory.
- Skills: `platform-dev skill print android|apple|windows|linux`; `install.sh` installs the binary
  and copies the skills into `~/.agents/skills/engineering/platform-dev/`.

## Verify

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
platform-dev doctor --json
```
