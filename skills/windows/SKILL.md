---
name: platform-dev-windows
description: Build Windows apps from Rust, run them in Wine, and drive QEMU/KVM Windows VMs.
version: 0.3.0
author: platform-dev-rs contributors
license: MIT
platforms: [linux, macos, windows]
metadata:
  lobotomy:
    tags: [windows, rust, mingw, wine, qemu, msix, powershell]
    related_skills: [platform-dev-linux, platform-dev-apple, platform-dev-android, platform-dev-all-hardware-release]
prerequisites:
  commands: [platform-dev]
---

# Windows Dev (Cross-compile, Wine, VM)

`platform-dev windows ...` checks and sets up the `x86_64-pc-windows-gnu` Rust target, cross-builds
with cargo, and runs `.exe` binaries under Wine. Windows VMs use the Linux QEMU/KVM helper
(`platform-dev linux vm`). MSIX packaging and PowerShell commands are listed below for a real
Windows host or VM.

## Quick start

```sh
platform-dev windows setup-gnu              # rustup target, mingw gcc/ld, wine, qemu + next commands
platform-dev windows setup-gnu --json
platform-dev windows setup-gnu --install    # rustup target add x86_64-pc-windows-gnu if missing
platform-dev windows cross --dir . --release
platform-dev windows run-wine target/x86_64-pc-windows-gnu/release/app.exe -- --flag value
platform-dev windows run-wine app.exe --dry-run
```

## Toolchain setup

```sh
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64   # Debian/Ubuntu: provides x86_64-w64-mingw32-gcc
brew install mingw-w64                  # macOS
sudo apt install wine64                 # to run .exe on Linux
```

Cargo's GNU Windows target links with `x86_64-w64-mingw32-gcc` by default. If only
`x86_64-w64-mingw32-ld` is installed, cargo fails at link time — install the gcc wrapper or point
`.cargo/config.toml` at a linker you actually have:

```toml
[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
```

Build:

```sh
cargo build --target x86_64-pc-windows-gnu --release
ls target/x86_64-pc-windows-gnu/release/app.exe
```

## Running with Wine

```sh
wine target/x86_64-pc-windows-gnu/release/app.exe
WINEPREFIX=~/.wine-app wine app.exe
wineboot --init        # first-run prefix creation, headless-friendly
```

Wine is a compatibility layer, not Windows: expect gaps in COM, drivers, DirectX beyond D3D11 via
DXVK, services and kernel APIs. Anything that must match Windows exactly belongs in a VM.

## Windows VM lifecycle (QEMU/KVM)

`platform-dev windows vm` owns the whole lifecycle in Rust (argv only, no shell strings). Each VM
lives in `~/vms/<name>/` (override root with `PLATFORM_DEV_WINDOWS_VM_DIR`, or `--dir` on create)
with `<name>.json` metadata, `<name>.qcow2`, `qemu.pid`, `qemu.log` and `qmp.sock`.

```sh
# fresh disk from an installer ISO
platform-dev windows vm create --name win11 --iso ~/isos/Win11.iso --mem 4G --cpus 4 --disk 40G
# or an overlay on an existing qcow2 (base file stays untouched; overlay inherits base size)
platform-dev windows vm create --name win11-test --qcow2 ~/vms/tiny11/win11.qcow2 --disk-bus ide --vnc-port 5909

platform-dev windows vm list [--json]                 # metadata + running state from pidfile
platform-dev windows vm run --name win11 --headless --port 13389 [--guest-agent] [--dry-run]
platform-dev windows vm screenshot --name win11 --out shot.png   # QMP screendump -> PNG
platform-dev windows vm share --name win11 --dir ~/share         # -virtfs local,...,mount_tag=share
platform-dev windows vm exec --name win11 --exe 'C:\tools\app.exe' -- --version
platform-dev windows vm smoke-test --name win11 --exe 'C:\tools\app.exe'
platform-dev windows vm stop --name win11 [--force]   # QMP system_powerdown, then TERM/KILL
```

- `run` builds: `-machine q35 -accel kvm -cpu host -smp N -m M`, virtio disk
  (`-drive ...,if=none,id=disk0,format=qcow2 -device virtio-blk-pci,drive=disk0`; `--disk-bus ide`
  uses `ide-hd,bus=ide.0` for images without virtio drivers), `e1000e` user NIC, optional
  `hostfwd=tcp:127.0.0.1:<port>-:3389` via `--port`, `qemu-xhci` + `usb-tablet`, HDA audio,
  optional `-virtfs` share, optional guest-agent channel, VNC on `127.0.0.1:<vnc-port-5900>` when
  headless/`vnc`, and a QMP unix socket. It spawns detached and writes `qemu.pid`.
- `screenshot` talks QMP (`qmp_capabilities` + `screendump` with `format: png`) over the unix
  socket — no VNC client or `socat` needed; the PNG magic is checked.
- `stop` sends QMP `system_powerdown`, waits up to 20 s, then SIGTERM, then SIGKILL. `--force` is
  SIGKILL immediately. Never kills an unrelated process: pidfile + pid liveness are checked.
- `--port` is RDP (guest 3389); add `--guest-agent` only when Windows has `qemu-guest-agent`
  installed (virtio-serial channel `org.qemu.guest_agent.0`). `exec`/`smoke-test` exit 1 with
  "not available without guest agent" when the channel is absent — that is expected.
- **Sharing files**: `-virtfs` is 9p and Windows has no inbox 9p client. Options: QEMU SMB
  (`-netdev user,id=net0,smb=<dir>`, host needs samba, open `\\10.0.2.4\qemu` in Explorer),
  WinFsp + a VirtIO-FS driver, or a FAT/ISO virtual disk. Changing a share needs a VM restart.
- Windows 11 stock installer needs TPM 2.0 + Secure Boot (swtpm); Windows 10/Server SKUs or
  prebuilt images (tiny11) boot without it. KVM must be usable (`/dev/kvm` r/w, user in `kvm`
  group); without it `run` falls back to `-accel tcg -cpu qemu64` and warns (very slow).
- The generic `platform-dev linux vm` helper still exists for Linux guests; use `windows vm` for
  Windows because it adds metadata, pidfile, QMP screenshot/stop and guest-agent exec.
- `virt-manager` (libvirt) is the GUI alternative: `sudo apt install virt-manager`, `virsh list --all`.

## MSIX packaging (on Windows)

```powershell
# AppxManifest.xml: Identity Name/Publisher/Version, Capabilities, Application Executable
makeappx.exe pack /d .\AppDir /p .\App.msix
signtool.exe sign /fd SHA256 /a .\App.msix
Add-AppxPackage .\App.msix
```

- `Publisher` in the manifest must match the signing certificate subject exactly.
- Desktop Bridge apps need `runFullTrust` in `<rescap:Capability>`; MSIX requires Windows 10 1809+.
- Sign with a trusted certificate (self-signed certs must be installed to `TrustedPeople` on the test PC).

## PowerShell

```sh
pwsh -NoProfile -Command "Get-ChildItem Env: | Where-Object Name -like 'RUST*'"
powershell.exe -NoProfile -Command "& { .\app.exe --flag }"
```

## Pitfalls

- **GNU vs MSVC targets**: `x86_64-pc-windows-gnu` cannot link MSVC import libraries and does not
  support some MSVC-only crates; build `x86_64-pc-windows-msvc` on a Windows host or CI
  (`windows-latest`) when you need native MSVC.
- **Missing gcc**: `rustup target add` alone is not enough on Linux; the mingw gcc wrapper is the
  linker cargo invokes. Run `platform-dev windows setup-gnu` and read the notes.
- **Path separators in Wine**: pass Windows-style paths to the program itself; Wine translates the
  Unix path argument it receives.
- **Wine output is noisy**: fixme/err lines on stderr do not always mean failure; check the exit code
  (`platform-dev windows run-wine` returns it).
- **Networking in QEMU**: `-nic user` gives outbound NAT only; host-to-guest needs a port forward
  (`hostfwd=tcp::2222-:22`) or a bridge.
- **MSIX identity**: changing the manifest `Publisher` without re-signing breaks `Add-AppxPackage`.

## Verify

```sh
platform-dev windows setup-gnu --json
file target/x86_64-pc-windows-gnu/release/app.exe     # PE32+ executable (console) x86-64
platform-dev windows run-wine target/x86_64-pc-windows-gnu/release/app.exe -- --version
```

## Related

- `platform-dev skill print linux` for QEMU/KVM and packaging on the host.
- `platform-dev skill print apple` for macOS and iOS builds.
