<div align="center">

<pre>
 █▀█ █░░ ▄▀█ ▀█▀ █▀▀ █▀█ █▀█ █▀▄▀█   █▀▄ █▀▀ █░█
 █▀▀ █▄▄ █▀█ ░█░ █▀░ █▄█ █▀▄ █░▀░█   █▄▀ ██▄ ▀▄▀
</pre>

**Develop and emulate on Android, Apple, Windows and Linux — one Rust CLI, one skill per platform.**

[![Rust](https://img.shields.io/badge/rust-1.80%2B-orange?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![CI](https://img.shields.io/github/actions/workflow/status/hunterlaidlawwork/platform-dev-rs/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/hunterlaidlawwork/platform-dev-rs/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)
[![platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows-9aa7b4?style=flat-square)](https://www.rust-lang.org)
[![skills](https://img.shields.io/badge/skills-4%20platforms-6f42c1?style=flat-square)](#skills)
[![version](https://img.shields.io/badge/version-0.1.0-informational?style=flat-square)](https://github.com/hunterlaidlawwork/platform-dev-rs/releases/latest)

<img src="docs/img/hero.png" alt="platform-dev doctor, android boot, apple sim list and skill list output on a Linux host" width="760">

</div>

---

## What this part is

**What:** Rust CLI (`platform-dev`) and Hermes skill pack for Android, Apple (iOS/macOS), Windows and Linux: SDK/tool doctor, AVD list and emulator boot, adb devices/install/logcat/screenshot/shell, NDK cross-compile env, Gradle and scrcpy; Xcode/`simctl` with honest macOS-only checks plus SwiftUI/C scaffolding; Windows GNU cross-build and Wine runs; a QEMU/KVM VM helper; and one bundled `SKILL.md` per platform printed by `skill print`.
**Why:** Every platform keeps its dev and emulation workflow in one place — a scriptable CLI that shells out to the real tools with fixed argv and four skills that tell an agent the exact commands and pitfalls.
**Interfaces:** CLI `platform-dev doctor | targets | android ... | apple ... | windows ... | linux ... | skill list|print <platform>`; plugins agent skills `platform-dev-android`, `platform-dev-apple`, `platform-dev-windows`, `platform-dev-linux`
**Health:** `platform-dev --version && platform-dev doctor && platform-dev skill list`
**Depends on:** none · **Used by:** hermes-mobile (Platform Dev screen) · self-description: `stack-part.json`

<!-- STACK:AUTO:START stack -->
<!-- STACK:AUTO:END stack -->

## About

`platform-dev` is the "where do I build and run this?" tool. It detects what is installed on the
host, drives it, and states plainly what cannot run here. `platform-dev doctor` reports the Android
SDK, Xcode tools, rustup targets, mingw, Wine, QEMU and KVM in one pass. `platform-dev targets`
turns that into a per-platform yes/no table. Each platform then has its own command group:

- **Android** — list AVDs, boot an emulator and wait for `sys.boot_completed`, list devices, install
  APKs, dump or follow logcat, save PNG screenshots through `adb exec-out screencap -p`, run adb
  shell commands, print NDK cross-compile exports (`aarch64-linux-android`), run `./gradlew`, launch
  scrcpy.
- **Apple** — check for Xcode/`xcrun simctl`/codesign, list and boot simulators, screenshot,
  install/launch apps, and scaffold `ios-swiftui`, `macos-swiftui`, `swift-cli` and `c` projects.
  On Linux every simulator command exits 3 with "requires a macOS host with Xcode"; it never
  fakes a simulator.
- **Windows** — check and add the `x86_64-pc-windows-gnu` rustup target, report the mingw linker,
  cross-build with cargo, and run `.exe` files under Wine (or a QEMU/KVM VM).
- **Linux** — QEMU/KVM VM helper (`qemu-img create`, `qemu-system-x86_64` with `-enable-kvm` and
  `-cpu host` when `/dev/kvm` is writable) and a flatpak/AppImage/systemd tool inventory.
- **Skills** — the four `skills/<platform>/SKILL.md` files are compiled into the binary:
  `platform-dev skill print android|apple|windows|linux`.

## Quick start

```sh
platform-dev doctor                          # what is installed on this host
platform-dev targets                         # per-platform yes/no table
platform-dev android list-avds
platform-dev android boot pixel --headless --wait 180
platform-dev android devices
platform-dev android install app-debug.apk --serial emulator-5554
platform-dev android logcat --lines 200 --tag ActivityManager
platform-dev android shot --out /tmp/shot.png --serial emulator-5554
platform-dev android ndk-env --target aarch64-linux-android --api 26
platform-dev apple check                     # honest on Linux: requires macOS host with Xcode
platform-dev apple scaffold ios-swiftui Demo --out ~/src/Demo
platform-dev windows setup-gnu
platform-dev windows cross --release
platform-dev windows run-wine app.exe -- --flag
platform-dev linux vm list
platform-dev linux vm create --name ubuntu --iso ubuntu.iso --disk-gb 32
platform-dev linux vm run --name ubuntu --iso ubuntu.iso
platform-dev skill print android
```

Global flags: `--sdk DIR` (Android SDK root; default `$PLATFORM_DEV_ANDROID_SDK`, `$ANDROID_HOME`,
`$ANDROID_SDK_ROOT`, `~/.Android/Sdk` — the CLI looks for `~/Android/Sdk`), `--json` where the
command supports it.

## Install

```sh
sh install.sh                 # builds with cargo, installs ~/.local/bin/platform-dev + skills
# or
cargo install --path . --locked
```

`install.sh` puts the binary in `$PREFIX/bin` (default `~/.local/bin`) and copies the four skills
to `~/.agents/skills/engineering/platform-dev/<platform>/SKILL.md` (override with `SKILLS_DIR`).
It is idempotent and verifies the prebuilt binary against `SHA256SUMS.txt` when cargo is missing.

## Commands

| Command | What it does |
|---|---|
| `platform-dev doctor [--json]` | Report Android SDK tools, AVDs, Xcode, rustup/mingw/Wine, QEMU/KVM, flatpak and systemctl on this host |
| `platform-dev targets [--json]` | Per-platform availability for android, apple, windows, linux |
| `platform-dev skill list [--json]` / `skill print <platform>` | List bundled skills or print one SKILL.md |

### Android

| Command | Runs |
|---|---|
| `android list-avds [--json]` | `emulator -list-avds` (falls back to `~/.android/avd/*.ini`) |
| `android devices [--json]` | `adb devices -l` |
| `android boot AVD [--headless] [--cold] [--port 5554] [--wait 180] [--gpu MODE] [--dry-run]` | `emulator -avd AVD -port N -no-snapshot-save [-no-window] -gpu ...`, then polls `adb -s emulator-N shell getprop sys.boot_completed` |
| `android install APK [--serial S] [--no-reinstall]` | `adb [-s S] install -r APK` |
| `android logcat [--serial S] [--lines N] [--tag T] [--follow] [--clear]` | `adb logcat -d -t N [-s T]` (or `logcat -c` / streaming) |
| `android shot [--out FILE] [--serial S]` | `adb exec-out screencap -p > FILE`, then checks the PNG signature |
| `android shell [--serial S] -- CMD...` | `adb shell CMD...` (argv, no local shell) |
| `android ndk-env [--target aarch64-linux-android] [--api 26] [--json]` | Prints `export` lines for `CC_*`, `AR_*`, `RANLIB_*`, `CARGO_TARGET_*_LINKER` from `$SDK/ndk/<newest>` |
| `android gradle [--dir DIR] [--task TASK] [--release] [--dry-run]` | `./gradlew assembleDebug|assembleRelease|TASK` |
| `android scrcpy [--serial S] [--dry-run] [-- EXTRA...]` | `scrcpy -s S EXTRA...` |

### Apple (iOS / macOS)

| Command | Runs |
|---|---|
| `apple check [--json]` | Reports `xcode-select`, `xcodebuild`, `xcrun`, `simctl`, `swift`, `codesign`; unavailable on Linux with the reason |
| `apple sim list [--available] [--json]` | `xcrun simctl list devices --json` (macOS); exits 3 on other hosts |
| `apple sim boot UDID [--wait] [--open]` | `xcrun simctl boot` + `bootstatus -b` + `open -a Simulator` |
| `apple sim screenshot OUT [--udid UDID]` | `xcrun simctl io UDID screenshot OUT` |
| `apple sim install APP [--udid UDID]` / `launch BUNDLE` / `shutdown [--udid UDID]` | `xcrun simctl install|launch|shutdown` |
| `apple scaffold ios-swiftui|macos-swiftui|swift-cli|c NAME --out DIR` | Writes a project scaffold on any host; never overwrites existing files |

### Windows

| Command | Runs |
|---|---|
| `windows setup-gnu [--install] [--dry-run] [--json]` | Checks `rustup target list --installed`, `x86_64-w64-mingw32-gcc/ld`, Wine, QEMU; `--install` runs `rustup target add x86_64-pc-windows-gnu` |
| `windows cross [--dir DIR] [--release] [--dry-run]` | `cargo build --target x86_64-pc-windows-gnu [--release]` |
| `windows run-wine EXE [--dry-run] [-- ARGS...]` | `wine EXE ARGS...` |

### Linux

| Command | Runs |
|---|---|
| `linux vm list [--json]` | qcow2 disks in `~/.local/share/platform-dev/vms`, libvirt domains, tool inventory |
| `linux vm create --name NAME --iso FILE [--disk-gb 32] [--mem-mb 4096] [--cpus 2] [--dry-run]` | `qemu-img create -f qcow2 <vm-dir>/<name>.qcow2 NG` |
| `linux vm run --name NAME [--iso FILE] [--mem-mb N] [--cpus N] [--display gtk|sdl|none] [--dry-run]` | `qemu-system-x86_64 -name ... -m ... -smp ... [-enable-kvm -cpu host] -drive file=...,if=virtio,format=qcow2 [-cdrom ISO -boot d] -nic user,model=virtio-net-pci -display ...` |
| `linux vm check [--json]` | qemu-system, qemu-img, virsh, flatpak, appimagetool, systemctl, `/dev/kvm` |

Exit codes: `0` ok, `1` runtime failure, `2` usage error, `3` not supported on this host (Apple
simulator commands on Linux).

## Platform matrix

| Platform | Develop/build here | Emulate here | Notes |
|---|---|---|---|
| Android | Yes (Gradle, cargo-apk, NDK) | Yes (AVD/emulator; KVM for x86_64 images) | Needs Android SDK at `~/Android/Sdk` or `--sdk` |
| Apple (iOS/macOS) | Scaffold on any host; build only on macOS | Simulator only on macOS with Xcode | Linux exits 3 with the real reason; QEMU cannot legally/practically emulate macOS on non-Apple hardware |
| Windows | Cross-compile `x86_64-pc-windows-gnu` with mingw | Wine, or QEMU/KVM Windows VM | MSVC-only crates need a Windows host or CI |
| Linux | Native cargo build | QEMU/KVM VM helper | Uses `/dev/kvm` when readable/writable |

## Skills

| Skill | Repo path | Installed path | Print it |
|---|---|---|---|
| `platform-dev-android` | `skills/android/SKILL.md` | `~/.agents/skills/engineering/platform-dev/android/SKILL.md` | `platform-dev skill print android` |
| `platform-dev-apple` | `skills/apple/SKILL.md` | `~/.agents/skills/engineering/platform-dev/apple/SKILL.md` | `platform-dev skill print apple` |
| `platform-dev-windows` | `skills/windows/SKILL.md` | `~/.agents/skills/engineering/platform-dev/windows/SKILL.md` | `platform-dev skill print windows` |
| `platform-dev-linux` | `skills/linux/SKILL.md` | `~/.agents/skills/engineering/platform-dev/linux/SKILL.md` | `platform-dev skill print linux` |

The binary embeds the same files (`include_str!`), and a test asserts `skill print <p>` equals
`skills/<p>/SKILL.md` byte for byte.

## Tests

```sh
cargo test --locked                                  # 30 unit + 19 integration tests
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --document-private-items
cargo build --release --locked
sh -n install.sh && sh -n examples/demo.sh
sh examples/demo.sh
```

Integration tests in `tests/cli.rs` build fake SDK trees, fake `adb`, `emulator`, `rustup`,
`mingw-gcc`, `wine`, `scrcpy`, `qemu-img` and `qemu-system-x86_64` stubs in a temp directory and
drive the built binary through every subcommand — including boot polling, PNG screenshot
validation, NDK exports, scaffold overwrite refusal, the Linux/macOS truth check, VM create/run and
`skill print` parity. Nothing touches a real device, emulator or network.

## Docs

- [docs/MANUAL.md](docs/MANUAL.md) — every command, flag, output shape and exit code
- [ARCHITECTURE.md](ARCHITECTURE.md) — modules, tool resolution, data flow, how to add a platform
- [CONTRIBUTING.md](CONTRIBUTING.md) — gates a change must pass
- [SECURITY.md](SECURITY.md) — what the CLI runs, reads and never sends
- [CHANGELOG.md](CHANGELOG.md) and [RELEASE_NOTES.md](RELEASE_NOTES.md)

## Stack

Part of the Hermes stack of independent Rust repos: `hermes-powerkit`, `littlebit-hermes-rs`,
`lobby-multiplayer-rs`, `lobby-hub-rs`, `free-council-rs`, `hermes-tui-rs`, `researcher-loop-rs`,
`audit-agent-rs`, `powerkit-android`, `bot-avatars-rs`, and this part `platform-dev-rs`
([hermes-stack](https://github.com/hunterlaidlawwork/hermes-stack)). Rust Hermes (hermes-mobile)
can wire the CLI into a Platform Dev screen; integration notes live in that repo's
`incoming/platform-dev/PLATFORM-DEV.md`.

## Credits

Built with and on the shoulders of these projects — thank you to their authors and maintainers:

- **Rust, Cargo, rustup, clippy and rustfmt** — the Rust Project Developers and contributors
  (rust-lang.org).
- **[clap](https://github.com/clap-rs/clap)** — clap-rs contributors; argument parsing.
- **[serde](https://github.com/serde-rs/serde) / [serde_json](https://github.com/serde-rs/json)** —
  Erick Tryzelaar, David Tolnay and contributors; JSON reports and parsing.
- **Android SDK tools** — the Android Open Source Project (adb, emulator, avdmanager, sdkmanager,
  system images, NDK clang toolchain) and Google; **Gradle** — Gradle Inc. and contributors;
  **cargo-apk** — the rust-mobile project (github.com/rust-mobile/cargo-apk);
  **[scrcpy](https://github.com/Genymobile/scrcpy)** — Romain Vimont (Genymobile) and contributors.
- **[QEMU](https://www.qemu.org/)** — Fabrice Bellard, the QEMU team and contributors.
- **[Wine](https://www.winehq.org/)** — the WineHQ project and contributors.
- **mingw-w64, GNU Binutils, LLVM/Clang** — the mingw-w64 project, the GNU Binutils team and the
  LLVM Project; linkers and cross toolchains used by the Windows GNU target.
- **Apple Xcode, xcodebuild, xcrun, simctl, Swift, SwiftUI, codesign** — Apple Inc.; the simulator
  workflow is documented against Apple's command line tools.
- **[XcodeGen](https://github.com/yonaskolb/XcodeGen)** — Yonas Kolb; `project.yml` in the iOS
  scaffold.
- **[CocoaPods](https://github.com/CocoaPods/CocoaPods)** — the CocoaPods contributors; notes in the
  Apple skill.
- **systemd** — Lennart Poettering and contributors; **Flatpak** — the Flatpak project and
  contributors; **Flatpak Builder** — the Flatpak Builder contributors;
  **[AppImageKit / appimagetool](https://github.com/AppImage/AppImageKit)** — the AppImage project
  (probono and contributors); **libvirt / virt-manager** — the libvirt and virt-manager projects;
  **Microsoft Windows / MSIX (makeappx, signtool), PowerShell** — Microsoft; documented for
  Windows hosts.
- **GitHub Actions** — `actions/checkout`, `Swatinem/rust-cache`,
  `EmbarkStudios/cargo-deny-action` and the RustSec `cargo-audit` project; CI gates.
- **shields.io** — badge images.

## License

MIT. See [LICENSE](LICENSE).
