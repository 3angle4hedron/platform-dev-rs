# Changelog

## 0.1.0

First release.

- CLI `platform-dev` with `doctor [--json]` and `targets [--json]` reporting real Android SDK,
  Apple/Xcode, rustup/mingw/Wine and QEMU/KVM tool status.
- Android: `list-avds`, `devices`, `boot` (headless/cold/port/wait/gpu/dry-run, polls
  `sys.boot_completed`), `install`, `logcat` (dump/follow/clear/tag/lines), `shot` (PNG magic
  checked), `shell`, `ndk-env` (CC/AR/RANLIB/CARGO_TARGET linker exports for
  aarch64-linux-android, armv7, x86_64, i686), `gradle`, `scrcpy`.
- Apple: `check`, `sim list|boot|screenshot|install|launch|shutdown` through `xcrun simctl` with
  exit code 3 and the real reason on non-macOS hosts; `scaffold ios-swiftui|macos-swiftui|swift-cli|c`
  writing SwiftUI/SwiftPM/C files and an XcodeGen `project.yml`.
- Windows: `setup-gnu` (rustup target, mingw gcc/ld, Wine, QEMU, `--install`), `cross`
  (`x86_64-pc-windows-gnu`), `run-wine`.
- Linux: `vm list|create|run|check` around `qemu-img` and `qemu-system-x86_64` with KVM detection
  and safe names, plus the flatpak/AppImage/systemd tool inventory.
- Skills: `skills/{android,apple,windows,linux}/SKILL.md` compiled into the binary; `skill list`,
  `skill print <platform>` (aliases ios/macos → apple); `install.sh` copies them to
  `~/.agents/skills/engineering/platform-dev/<platform>/`.
- Tests: 30 unit + 19 integration tests covering every subcommand against fake tools and SDK
  trees; CI gates fmt, clippy `-D warnings`, test, rustdoc `-D warnings`, release build, shell
  syntax and skill parity.
