# Manual

Every command, flag, output shape and exit code. Run `platform-dev --help` or
`platform-dev <group> --help` for the same text on the host.

## Global options

| Option | Effect |
|---|---|
| `--sdk DIR` | Android SDK root (default: `$PLATFORM_DEV_ANDROID_SDK`, `$ANDROID_HOME`, `$ANDROID_SDK_ROOT`, `~/Android/Sdk`) |
| `--json` | Pretty JSON on stdout for commands that support it (accepted anywhere on the command line) |
| `--version`, `-V` | Print `platform-dev <version>` |
| `--help`, `-h` | Command help |

Exit codes: `0` ok, `1` runtime failure, `2` usage error, `3` not supported on this host.
Errors are printed to stderr as `platform-dev: <message>`.

## doctor

```sh
platform-dev doctor [--json]
```

Reports the host OS/arch and, per platform, what exists: Android SDK root, adb, emulator,
avdmanager, sdkmanager, NDK, build-tools, platforms, system images, AVDs (source `emulator` or
`avd-dir`), scrcpy; Apple `available` + reason + xcode-select/xcodebuild/xcrun/simctl/swift/codesign;
Windows rustup, `x86_64-pc-windows-gnu` target, mingw gcc/ld, wine, qemu; Linux qemu-system,
qemu-img, virsh, flatpak, appimagetool, systemctl, KVM. Always exits 0.

JSON shape: `{"tool","version","host":{"os","arch","macos"},"android":{...},"apple":{...},
"windows":{...},"linux":{...}}`.

## targets

```sh
platform-dev targets [--json]
```

Four rows (`android`, `apple`, `windows`, `linux`) with `available`, `toolchain`, `summary`.
Apple is only `available: true` on macOS with Xcode; Windows is available when the rust target and
mingw gcc are installed; Linux is available on a Linux host.

## android

### list-avds

```sh
platform-dev android list-avds [--json]
```

Runs `emulator -list-avds`; falls back to `~/.android/avd/*.ini` with `source: "avd-dir"` when the
emulator binary is missing. JSON: `{"sdk","source","avds":[...]}`.

### devices

```sh
platform-dev android devices [--json]
```

Runs `adb devices -l`. Parses serial, state, `model`, `product`, `device`, `transport_id`.

### boot

```sh
platform-dev android boot AVD [--headless] [--cold] [--port 5554] [--wait 180] [--gpu MODE] [--dry-run]
```

Validates the AVD exists, then spawns
`emulator -avd AVD -port N [-no-snapshot|-no-snapshot-save] [-no-window] -gpu MODE`. Default GPU is
`swiftshader_indirect` when headless, otherwise `auto`. Polls
`adb -s emulator-N shell getprop sys.boot_completed` every 250 ms.
- Exit 2: AVD not found (message lists available AVDs).
- Exit 1: emulator missing/exited non-zero, no AVDs exist, or timeout (the emulator is killed).

### install

```sh
platform-dev android install APK [--serial S] [--no-reinstall]
```

Runs `adb [-s S] install -r APK` (drop `-r` with `--no-reinstall`). Exit 1 when the APK is missing or
adb fails.

### logcat

```sh
platform-dev android logcat [--serial S] [--lines 200] [--tag T] [--follow] [--clear]
```

Dump: `adb [-s S] logcat -d -t N [-s T]`. Follow: `adb [-s S] logcat [-s T]` with inherited stdio.
`--clear` runs `logcat -c` first.

### shot

```sh
platform-dev android shot [--out screenshot.png] [--serial S]
```

Runs `adb [-s S] exec-out screencap -p` with stdout written directly to the file. Verifies the file
is non-empty and starts with the PNG signature; removes it and exits 1 otherwise.

### shell

```sh
platform-dev android shell [--serial S] CMD [ARG...]
```

Runs `adb [-s S] shell CMD ARG...` as argv (no local shell). Propagates a non-zero exit code.

### ndk-env

```sh
platform-dev android ndk-env [--target aarch64-linux-android] [--api 26] [--json]
```

Targets: `aarch64-linux-android`, `armv7-linux-androideabi` (alias `armv7a-linux-androideabi`),
`x86_64-linux-android`, `i686-linux-android`. Uses the newest `$SDK/ndk/<version>`, host tag
`linux-x86_64` or `darwin-x86_64`, and the clang wrapper `<prefix><api>-clang`.

Prints `export ANDROID_HOME=`, `ANDROID_NDK_ROOT=`, `CC_<target_underscores>=`,
`AR_<target_underscores>=`, `RANLIB_<target_underscores>=`,
`CARGO_TARGET_<TARGET_UPPER>_LINKER=` and the cargo build line. `--json` returns `sdk`, `ndk`,
`target`, `api`, `clang`, `ar`, `ranlib`, `exports` map.
- Exit 2: unknown target. Exit 1: NDK or clang wrapper missing (lists wrappers found).

### gradle

```sh
platform-dev android gradle [--dir DIR] [--task TASK] [--release] [--dry-run]
```

Requires `./gradlew` (file + execute bit). Default task `assembleDebug`; `--release` →
`assembleRelease`; `--task` overrides. Runs in `DIR` with inherited stdio.

### scrcpy

```sh
platform-dev android scrcpy [--serial S] [--dry-run] [-- EXTRA...]
```

Runs `scrcpy -s S EXTRA...`; requires `scrcpy` on PATH.

## apple

### check

```sh
platform-dev apple check [--json]
```

Always exits 0. On non-macOS: `available: false`, `reason: "requires a macOS host with Xcode
(xcodebuild / xcrun simctl); this host is <os>"`, all tool paths `null`. On macOS: `xcode-select -p`,
paths for xcodebuild/xcrun/simctl/swift/codesign, `available` true when xcrun + simctl + xcodebuild
are present.

### sim

```sh
platform-dev apple sim list [--available] [--json]
platform-dev apple sim boot UDID [--wait] [--open]
platform-dev apple sim screenshot OUT [--udid UDID]
platform-dev apple sim install APP [--udid UDID]
platform-dev apple sim launch BUNDLE [--udid UDID]
platform-dev apple sim shutdown [--udid UDID]
```

All require macOS; otherwise exit 3 with the reason (`sim list --json` prints
`{"available":false,"host":"...","reason":"..."}` first). On macOS they run
`xcrun simctl list devices --json`, `boot UDID` (+ `bootstatus UDID -b`, `open -a Simulator`),
`io UDID|booted screenshot OUT`, `install`, `launch`, `shutdown UDID|all`. Default UDID for
screenshot/install/launch is `booted`.

### scaffold

```sh
platform-dev apple scaffold KIND NAME --out DIR
```

Kinds:
- `ios-swiftui` — `Package.swift` (`.iOS(.v17)`), `project.yml` (XcodeGen, bundle id
  `com.example.<lower>`), `Sources/<Name>Core/App.swift`, `ContentView.swift`, `README.md`.
- `macos-swiftui` — `Package.swift` (`.macOS(.v13)` executable), `Sources/<Name>/App.swift`,
  `ContentView.swift`, `README.md`.
- `swift-cli` — `Package.swift`, `Sources/<Name>/main.swift`, `README.md`.
- `c` — `main.c`, `Makefile` (clang/cc, tab-indented recipe), `README.md`.

Name: ASCII letter then letters/digits/underscore (exit 2 otherwise). Unknown kind: exit 2. Any
existing target file: exit 1 with `refusing to overwrite existing file ...`.

## windows

### setup-gnu

```sh
platform-dev windows setup-gnu [--install] [--dry-run] [--json]
```

Checks `rustup target list --installed` for `x86_64-pc-windows-gnu`, `x86_64-w64-mingw32-gcc`,
`x86_64-w64-mingw32-ld`, `wine`/`wine64`, `qemu-system-x86_64`. `--install` runs
`rustup target add x86_64-pc-windows-gnu` when missing (`--dry-run` prints it). Notes explain the
exact missing piece, including the common case of only `x86_64-w64-mingw32-ld` being installed.
JSON fields: `host`, `rustup`, `rust_target`, `rust_target_installed`, `mingw_gcc`, `mingw_ld`,
`wine`, `qemu`, `ready`, `notes`. Exit 0 when ready (rust target + mingw gcc), else 1.

### cross

```sh
platform-dev windows cross [--dir DIR] [--release] [--dry-run]
```

Runs `cargo build --target x86_64-pc-windows-gnu [--release]` in `DIR` (default cwd) using `$CARGO`
or `cargo` on PATH. Prints the artifact directory on success.

### run-wine

```sh
platform-dev windows run-wine EXE [--dry-run] [-- ARGS...]
```

Runs `wine EXE ARGS...` (or `wine64`). Exit 1 when the exe or Wine is missing; propagates the
program's exit code otherwise.

## linux

### vm list

```sh
platform-dev linux vm list [--json]
```

VM dir: `$PLATFORM_DEV_VM_DIR` or `~/.local/share/platform-dev/vms`. Lists `*.qcow2` disks (name,
display path, size), libvirt domains from `virsh list --all --name` when available, and the tool
inventory. JSON: `vm_dir`, `kvm`, `vms[]`, `libvirt_domains[]`, `tools`.

### vm create

```sh
platform-dev linux vm create --name NAME --iso FILE [--disk-gb 32] [--mem-mb 4096] [--cpus 2] [--dry-run]
```

Validates the name (`[A-Za-z0-9._-]`, no leading dot or dash — exit 2), the ISO exists, the disk does
not exist (exit 1 `refusing to overwrite`), and `qemu-img` is installed. Runs
`qemu-img create -f qcow2 <vm-dir>/<name>.qcow2 <N>G` and prints the next `vm run` command.

### vm run

```sh
platform-dev linux vm run --name NAME [--iso FILE] [--mem-mb 4096] [--cpus 2] [--display gtk|sdl|none] [--dry-run]
```

Builds `qemu-system-x86_64 -name NAME -m MEM -smp CPUS [-enable-kvm -cpu host|-cpu qemu64]
-drive file=<disk>,if=virtio,format=qcow2 [-cdrom ISO -boot d] -nic user,model=virtio-net-pci
-display DISPLAY`. `-enable-kvm -cpu host` only when `/dev/kvm` is readable/writable; otherwise a
note is printed. Missing disk → exit 1 with the create command. `--display` must be
`gtk`/`sdl`/`none` (exit 2 otherwise).

### vm check

```sh
platform-dev linux vm check [--json]
```

Host and tool inventory: `qemu_system`, `qemu_img`, `virsh`, `flatpak`, `appimagetool`, `systemctl`,
`kvm`, `notes`.

## skill

```sh
platform-dev skill list [--json]
platform-dev skill print <platform>
```

Platforms: `android`, `apple`, `windows`, `linux` (aliases `ios`, `macos`, `ios-macos`,
`apple-ios-macos`, `ios/macos` map to `apple`). Prints the embedded `skills/<platform>/SKILL.md`
verbatim. Unknown platform: exit 2 with the list.
