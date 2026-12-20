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
qemu-img, virsh, docker + docker-server (daemon version), flatpak, appimagetool, systemctl, KVM.
Always exits 0. Missing tools are reported as missing with an install hint; nothing is assumed.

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

Runs `scrcpy -s S EXTRA...`; resolves `scrcpy` from `$PLATFORM_DEV_SCRCPY`, `~/.local/opt/scrcpy/scrcpy`,
then PATH, and warns on stderr when the resolved version is older than 2.x (apt 1.25 fails on
Android 17 with `SurfaceControl.createDisplay`).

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

### vm create

```sh
platform-dev apple vm create --name N --image FILE [--opencore FILE] [--mem 8G] [--cpus 4] \
  [--disk 64G] [--ovmf-code FILE] [--ovmf-vars FILE] [--dir DIR] [--dry-run]
```

Creates a macOS VM directory (default `$PLATFORM_DEV_MACOS_VM_DIR` or `~/vms/macos/<name>`), a
qcow2 disk via `qemu-img create`, and `<name>.json` metadata. `--image` is an Apple
recovery/installer image you supply (no download; Apple licence note printed). `--opencore` is an
OpenCore qcow2 image (docker-osx / osx-KVM style; can also be passed at run). OVMF code/vars are
auto-detected under `/usr/share/OVMF` unless given; the vars template is copied per VM to
`OVMF_VARS.fd`. Refuses to overwrite an existing metadata/disk (exit 1); invalid name/mem/disk ->
exit 2.

### vm run

```sh
platform-dev apple vm run --name N [--install] [--headless] --osk STRING [--opencore FILE] \
  [--vm-dir DIR] [--dry-run]
```

Requires the disk, an OpenCore image, an OSK string (`--osk` or `$PLATFORM_DEV_OSK`) and OVMF
(exit 1 with the exact missing piece otherwise). Builds:
`qemu-system-x86_64 -name N -machine q35 -accel kvm -cpu Penryn,kvm=on,vendor=GenuineIntel,+invtsc,vmware-cpuid-freq=on
-smp CPUS -m MEM -device isa-applesmc,osk=OSK`, OVMF pflash code/vars, OpenCore on `ide.0`, target
disk on virtio-blk, optional `--install` image on `ide.2`, virtio NIC, xHCI/USB tablet/keyboard,
VNC headless display and QMP socket. `--dry-run` prints argv even without KVM; a real run requires
`/dev/kvm` (exit 1 otherwise). Detached spawn with `qemu.pid` and `qemu.log`.

### vm list / stop / screenshot

```sh
platform-dev apple vm list [--json]
platform-dev apple vm stop --name N [--force] [--vm-dir DIR]
platform-dev apple vm screenshot --name N --out FILE [--vm-dir DIR]
```

Same metadata/pidfile/QMP lifecycle as `windows vm`: JSON `{root,kvm,vms:[...]}`; stop via QMP
`system_powerdown`, then SIGTERM/SIGKILL (`--force` = SIGKILL); screenshot via QMP `screendump`
PNG with magic check.

### cross

```sh
platform-dev apple cross [--dir DIR] [--release] [--target TRIPLE] [--sdk DIR] [--osxcross DIR] [--dry-run]
```

Targets `x86_64-apple-darwin` (`o64-clang`/`o64-clang++`) or `aarch64-apple-darwin`
(`oa64-clang`/`oa64-clang++`). Finds osxcross via `--osxcross`, `$OSXCROSS_ROOT`, `$OSXCROSS`,
`~/osxcross`; SDK via `--sdk` or newest `MacOSX*.sdk` under `<osxcross>/SDK`. Runs
`cargo build --target TRIPLE [--release]` with `PATH`, `OSXCROSS_ROOT`, `SDKROOT`,
`CC_<triple_underscores>`, `CXX_<triple_underscores>`, `CARGO_TARGET_<TRIPLE_UPPER>_LINKER`.
Missing osxcross/SDK/wrappers exits 1 with setup instructions; `--dry-run` prints env + command.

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

### vm create

```sh
platform-dev windows vm create --name N --iso FILE|--qcow2 FILE [--mem 4G] [--cpus 4] \
  [--disk 40G] [--display vnc|gtk|none] [--vnc-port 5901] [--disk-bus virtio|ide] \
  [--dir DIR] [--dry-run]
```

Exactly one of `--iso` (fresh blank qcow2 from installer media) or `--qcow2` (qcow2 overlay
`-b <base> -F qcow2`, base file untouched; overlay inherits the base virtual size). Memory/disk
accept `4G`/`4096M`/`4096` forms. VM dir defaults to `$PLATFORM_DEV_WINDOWS_VM_DIR` or
`~/vms/<name>`; writes `<name>.qcow2` and `<name>.json` (schema, name, kind `windows`, dir, disk,
base, iso, mem_mb, cpus, disk_gb, display, vnc_port, disk_bus, share_dir, rdp_port, guest_agent,
created_unix). Refuses to overwrite existing files (exit 1); name/size/display/port errors -> exit 2.

### vm run

```sh
platform-dev windows vm run --name N [--headless] [--port HOSTPORT] [--guest-agent] \
  [--vm-dir DIR] [--dry-run]
```

Starts the VM detached (own process group, stdout/stderr -> `qemu.log`, pid -> `qemu.pid`).
Argv: `-name N -machine q35 -accel kvm -cpu host|-accel tcg -cpu qemu64 -smp CPUS -m MEM`,
`-drive file=DISK,if=none,id=disk0,format=qcow2` plus `virtio-blk-pci,drive=disk0` (or
`ide-hd,drive=disk0,bus=ide.0` with `--disk-bus ide`), optional ISO cdrom, `-netdev user,id=net0`
(+ `hostfwd=tcp:127.0.0.1:HOSTPORT-:3389` with `--port`), `e1000e` NIC, `qemu-xhci`+`usb-tablet`,
`-audiodev none,id=snd0` + `intel-hda` + `hda-duplex`, optional `-virtfs local,path=DIR,mount_tag=share,security_model=none`,
optional virtio-serial guest-agent chardev (`qga.sock`, `org.qemu.guest_agent.0`), display
`vnc` (`-display none -vnc 127.0.0.1:<vnc_port-5900>`)/`gtk`/`none`, and
`-qmp unix:<dir>/qmp.sock,server=on,wait=off`. `--headless` forces the VNC path. If QEMU exits
within 400 ms the error includes the log tail. Running VM -> exit 1 `already running`.

### vm list

```sh
platform-dev windows vm list [--json]
```

Scans `$PLATFORM_DEV_WINDOWS_VM_DIR` (default `~/vms`) one level deep for `<x>.json` metadata,
reports running state and pid from the pidfile (stale pidfiles are removed). JSON:
`{root,kvm,vms:[{...metadata, running, pid}]}`.

### vm stop

```sh
platform-dev windows vm stop --name N [--force] [--vm-dir DIR]
```

Graceful: QMP `system_powerdown`, wait up to 20 s, SIGTERM, wait 5 s, SIGKILL. `--force` sends
SIGKILL immediately. Prints the method used; `not running` (exit 0) when no live pid.

### vm screenshot

```sh
platform-dev windows vm screenshot --name N --out FILE [--vm-dir DIR]
```

Connects to `qmp.sock`, sends `qmp_capabilities` then
`{"execute":"screendump","arguments":{"filename":ABS,"format":"png"}}`, verifies PNG magic and
prints the byte count. Exit 1 when the VM is not running, QMP fails or output is not a PNG.

### vm share

```sh
platform-dev windows vm share --name N --dir DIR [--vm-dir DIR]
```

Stores `share_dir` in metadata so the next `vm run` passes
`-virtfs local,path=DIR,mount_tag=share,security_model=none`. Restart needed if running. Prints
Windows-side options: Windows has no inbox 9p client; use QEMU SMB (`-netdev user,id=net0,smb=DIR`,
host samba, `\\10.0.2.4\qemu`), WinFsp + VirtIO-FS, or a FAT/ISO disk.

### vm exec / smoke-test

```sh
platform-dev windows vm exec --name N --exe WINPATH [--timeout 30] [-- args...] [--vm-dir DIR]
platform-dev windows vm smoke-test --name N --exe WINPATH [--timeout 30] [-- args...] [--vm-dir DIR]
```

Requires a VM started with `--guest-agent` and `qemu-guest-agent` installed in Windows. Sends QMP
`guest-exec` (`capture-output`), polls `guest-exec-status`, decodes base64 stdout/stderr and
prints the exit; `smoke-test` additionally fails (exit 1) on a non-zero exit code. Without the
guest-agent channel: exit 1 `not available without guest agent (qemu-guest-agent on
org.qemu.guest_agent.0)`.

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

Host and tool inventory: `qemu_system`, `qemu_img`, `virsh`, `docker`, `docker_server`, `flatpak`,
`appimagetool`, `systemctl`, `kvm`, `notes`.

### container run

```sh
platform-dev linux container run --image IMAGE [--name N] [--detach] [--cmd "CMD ARGS"] [-- CMD ARGS...]
```

Runs `docker run --rm [-d] [--name N] IMAGE [CMD...]` with inherited stdio. `-- CMD ARGS...` is
passed as argv; `--cmd STRING` is split quote-aware into argv (single/double quotes, no shell).
Images starting with `-` and invalid names are rejected (exit 2). Docker missing or non-zero exit
-> exit 1.

### container list / stop

```sh
platform-dev linux container list [--json]
platform-dev linux container stop --name N
```

`list` runs `docker ps -a` (table with ID/Names/Image/Status; `--json` wraps the `{{json .}}`
lines as `{"containers":[...]}`). `stop` runs `docker stop N`. Containers have no display, so
screenshots do not apply.

## phone

Use a real Android phone from the desktop. `adb` resolves `$SDK/platform-tools/adb`, then
`~/.local/opt/scrcpy/adb`, then `adb` on PATH. `scrcpy` resolves `$PLATFORM_DEV_SCRCPY` (executable),
then `~/.local/opt/scrcpy/scrcpy`, then `scrcpy` on PATH; when `scrcpy --version` reports a major
version below 2 a warning goes to stderr (the apt 1.25 build fails on Android 17 with
`NoSuchMethodException ... SurfaceControl.createDisplay`).

Default device: explicit `--serial`, else the best usable `state == device` row — USB over
wireless (`ip:port`), physical devices over headsets (model/product/device containing
`quest`, `oculus` or `vr`) and emulators (`emulator-*`). Stable on ties.

### devices

```sh
platform-dev phone devices [--json]
```

`adb devices -l`; text output marks the default phone with `*`. JSON:
`{"adb","devices":[{serial,state,model?,product?,device?,transport_id?}],"default"}`.

### launch

```sh
platform-dev phone launch [--app ai.lobotomy.mobile] [--serial S] [--max-size 1024]
                          [--window-title "Lobotomy Labs Agent (Android)"] [--no-mirror]
                          [--no-reverse] [--gateway-port 9120] [--dry-run] [-- EXTRA...]
```

1. `adb -s S reverse tcp:PORT tcp:PORT` (best effort; a failure prints a warning, unless
   `--no-reverse`).
2. `adb -s S shell monkey -p APP -c android.intent.category.LAUNCHER 1`; if that fails and the app
   is `ai.lobotomy.mobile`, falls back to `adb -s S shell am start -n ai.lobotomy.mobile/android.app.NativeActivity`.
3. Unless `--no-mirror`, runs `scrcpy -s S --window-title TITLE --max-size N EXTRA...`.

`--dry-run` prints the resolved commands without running reverse, launch or scrcpy (it still calls
`adb devices -l` when no `--serial` was given). Exit 1 when no usable phone is attached.

### mirror

```sh
platform-dev phone mirror [--serial S] [--max-size 1024] [--window-title T] [--dry-run] [-- EXTRA...]
```

Runs scrcpy with the resolved 2+ binary and warns on old versions. `--dry-run` prints the argv.

### reverse

```sh
platform-dev phone reverse [--port 9120] [--serial S] [--remove] [--list]
```

`adb -s S reverse tcp:P tcp:P` (default 9120 — the Lobotomy Labs gateway's USB fallback),
`--remove` runs `adb -s S reverse --remove tcp:P`, `--list` prints active rules.

### screenshot

```sh
platform-dev phone screenshot [--out phone-screenshot.png] [--serial S]
```

`adb -s S exec-out screencap -p` written straight to the file, non-empty and PNG-magic checked.

### logcat

```sh
platform-dev phone logcat [--serial S] [--lines 200] [--tag T] [--follow] [--clear]
```

Same as `android logcat` with the default phone selected.

### wireless-pair

```sh
platform-dev phone wireless-pair <ip:pair-port> <6-digit-code> [--connect <ip:port>]
```

`adb pair ADDR CODE`; with `--connect`, also `adb connect ADDR` (the connect port on the Wireless
debugging screen differs from the pairing port). Fails when adb prints `Failed` or the exit is
non-zero.

### install-apk

```sh
platform-dev phone install-apk APK [--serial S] [--no-reinstall]
```

`adb -s S install -r APK` on the default phone.

## skill

```sh
platform-dev skill list [--json]
platform-dev skill print <platform>
platform-dev skill install [platform] [--dry-run] [--json]
```

Platforms: `android`, `apple`, `windows`, `linux`, `all-hardware-release` (aliases `ios`, `macos`,
`ios-macos`, `apple-ios-macos`, `ios/macos` map to `apple`; `all-hardware`, `release` map to
`all-hardware-release`). `print` writes the embedded `skills/<platform>/SKILL.md` verbatim.
`install` copies every bundled skill (or one `platform`) to
`$SKILLS_DIR/<platform>/SKILL.md`, default `~/.agents/skills/engineering/platform-dev/`; it
reports `installed:`, `unchanged:`, `would install:` or `would update:`, and `--json` returns
rows of `{platform, skill_name, path, bytes, status}`. Unknown platform: exit 2 with the list.
