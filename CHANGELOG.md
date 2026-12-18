# Changelog

## 0.3.0

All-hardware release playbook as a fifth bundled skill, installed through the CLI.

- **New skill `skills/all-hardware-release/SKILL.md`** (`platform-dev-all-hardware-release`):
  the full release playbook — per-platform target triples, runner labels, build commands and
  artifact names for Linux (x86_64, aarch64), Windows (x64, arm64), macOS (arm64, x86_64),
  Android (arm64-v8a, x86_64, armeabi-v7a) and iOS (device + simulator); free Apple runner facts
  (ad-hoc `codesign --sign -`, simulator apps need no signing, no paid Developer Program);
  runtime-test recipes per platform (Xvfb, adb install/screencap/logcat portrait+landscape,
  QEMU Windows VM smoke test, `simctl boot/install/launch/screenshot`); verification checklist
  (SHA256SUMS, tag == `Cargo.toml`, stack-sync, real-surface rule); pitfalls (glutin/glow has no
  iOS backend, rfd has no iOS backend, keyring per-target features, NDK env, Windows console
  subsystem, arm64 runner labels, exit codes); and a minimal copy-paste workflow.
- **`platform-dev skill install [platform] [--dry-run] [--json]`**: copies the embedded
  `SKILL.md` files to `$SKILLS_DIR/<platform>/` or `~/.agents/skills/engineering/platform-dev/`,
  idempotent (`installed:` / `unchanged:` / `would install:` / `would update:`).
- **Skills**: `skill list` now shows five skills; `all-hardware`, `release` and
  `all-hardware-release` resolve in `skill print` / `skill install`.
- **install.sh**: copies the fifth skill; README, MANUAL, ARCHITECTURE, CI parity loop and
  `stack-part.json` updated to five skills.
- **Tests**: 48 unit + 23 integration tests (skill install dry-run/write/idempotent/single/unknown,
  five-skill list and alias resolution, repo-file parity for every skill).

## 0.2.0

Emulators and VMs are now orchestrated in Rust (argv-only `Command` calls, no shell interpolation).

- **Windows VM lifecycle** (`windows vm create|run|list|stop|screenshot|share|exec|smoke-test`):
  `create` builds a fresh qcow2 from `--iso` or a qcow2 overlay on `--qcow2` (base untouched) and
  writes `<name>.json` metadata in `~/vms/<name>/` (`PLATFORM_DEV_WINDOWS_VM_DIR` / `--dir`
  override). `run` builds the QEMU argv (`-machine q35 -accel kvm -cpu host`, virtio or ide disk,
  e1000e user NIC with optional RDP `hostfwd`, xHCI/tablet, HDA audio, optional `-virtfs` share,
  optional virtio-serial guest-agent channel, VNC and QMP socket) and spawns detached with pidfile
  and log. `screenshot` talks QMP over a Unix socket (`qmp_capabilities`, `screendump` PNG,
  magic-checked). `stop` sends QMP `system_powerdown`, then SIGTERM, then SIGKILL (`--force`).
  `share` stores a host dir for `-virtfs ... mount_tag=share` and documents the Windows side (no
  inbox 9p client; use QEMU SMB, WinFsp/VirtIO-FS or a FAT/ISO disk). `exec`/`smoke-test` use QMP
  `guest-exec`/`guest-exec-status` with base64 output decoding when a guest agent is configured,
  and fail honestly with "not available without guest agent" otherwise.
- **QMP client** (`src/qmp.rs`): newline JSON over `std::os::unix::net::UnixStream`; capability
  handshake, event skipping, error mapping, screendump, powerdown, guest-exec; pure request
  builders and response/status parsers.
- **macOS VM orchestrator** (`apple vm create|run|list|stop|screenshot`): honest QEMU/KVM
  orchestrator for x86_64 macOS — `-machine q35 -accel kvm -cpu Penryn,...`, `isa-applesmc` OSK,
  OVMF pflash (auto-detected in `/usr/share/OVMF`, per-VM vars copy), OpenCore on ide.0, target
  disk, optional install image, virtio NIC/USB, VNC + QMP. Never downloads Apple images or
  OpenCore; requires a user-supplied Apple image, OpenCore, OSK and KVM and errors honestly when
  any is missing; prints Apple's licence note. Same QMP screenshot/stop lifecycle.
- **macOS cross build** (`apple cross`): drives `cargo build --target x86_64-apple-darwin |
  aarch64-apple-darwin` with osxcross wrappers (`o64-clang`/`oa64-clang`), `SDKROOT`,
  `OSXCROSS_ROOT`, `CARGO_TARGET_*_LINKER`; exits 1 with setup steps when osxcross or the Apple
  SDK is missing.
- **Linux containers** (`linux container run|list|stop`): `docker run --rm [-d] [--name N]
  IMAGE [CMD...]`, `docker ps -a`, `docker stop`; `--cmd "STRING"` is split quote-aware into argv
  and never passed to a shell.
- **Doctor**: reports docker CLI + daemon version (and missing/unreachable notes) alongside
  qemu-system/qemu-img, KVM, adb/emulator and the other platform tools; `linux vm check` includes
  `docker` and `docker_server`.
- **Skills**: all four `skills/*/SKILL.md` updated with the new commands and version 0.2.0.
- **Tests**: 47 unit + 22 integration tests (QMP over a fake Unix socket server, detached
  spawn/stop, VM metadata/overlay/argv, Windows VM lifecycle with fake qemu, macOS VM +
  osxcross, Linux containers, doctor/targets). Gates: fmt, clippy `-D warnings`, test, rustdoc
  `-D warnings`, release build.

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
