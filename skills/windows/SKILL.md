---
name: platform-dev-windows
description: Build Windows apps from Rust, run them in Wine, and use QEMU/virt-manager Windows VMs.
version: 0.1.0
author: platform-dev-rs contributors
license: MIT
platforms: [linux, macos, windows]
metadata:
  hermes:
    tags: [windows, rust, mingw, wine, qemu, msix, powershell]
    related_skills: [platform-dev-linux, platform-dev-apple, platform-dev-android]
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

## Windows VM with QEMU/KVM

```sh
platform-dev linux vm create --name win11 --iso ~/isos/Win11.iso --disk-gb 64 --mem-mb 8192 --cpus 4
platform-dev linux vm run --name win11 --iso ~/isos/Win11.iso --mem-mb 8192 --cpus 4
# later boots (installer detached):
platform-dev linux vm run --name win11 --mem-mb 8192 --cpus 4
```

- Attach the `virtio-win.iso` driver image during Windows setup if you keep `if=virtio`; otherwise
  switch the disk to `if=ide`/`sata` in your own qemu command.
- `virt-manager` (libvirt) is the GUI alternative: `sudo apt install virt-manager`, `virsh list --all`.
- Windows 11 needs TPM 2.0 + Secure Boot for the stock installer; add `-machine q35` with swtpm, or
  use Windows 10 / a server SKU for simpler VM tests.
- KVM must be usable (`/dev/kvm` r/w, user in `kvm` group); without it QEMU runs unaccelerated and
  Windows is painfully slow.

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
