---
name: platform-dev-linux
description: Build native Linux apps, run QEMU/KVM VMs, and ship Flatpak, AppImage and systemd units.
version: 0.1.0
author: platform-dev-rs contributors
license: MIT
platforms: [linux]
metadata:
  hermes:
    tags: [linux, qemu, kvm, flatpak, appimage, systemd, cargo]
    related_skills: [platform-dev-windows, platform-dev-apple, platform-dev-android]
prerequisites:
  commands: [platform-dev]
---

# Linux Dev, Emulation and Packaging

`platform-dev linux ...` is a QEMU/KVM VM helper and a host tool inventory. Everything else on
Linux is native: `cargo build --release`, run the binary, package it as Flatpak or AppImage, and
run services with systemd user units.

## Host check

```sh
platform-dev doctor                       # android, apple, windows, linux tool status on this host
platform-dev linux vm check --json        # qemu-system, qemu-img, virsh, flatpak, appimagetool, systemctl, kvm
platform-dev targets --json
```

## Native build and run

```sh
cargo build --release --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
./target/release/app
```

For GUI tools, egui/eframe (`cargo run --release`) is the stack default; no Electron or webview
wrappers.

## QEMU/KVM VM helper

```sh
platform-dev linux vm list                # qcow2 disks in ~/.local/share/platform-dev/vms + libvirt domains
platform-dev linux vm create --name ubuntu --iso ~/isos/ubuntu-24.04.iso --disk-gb 32 --dry-run
platform-dev linux vm create --name ubuntu --iso ~/isos/ubuntu-24.04.iso --disk-gb 32
platform-dev linux vm run --name ubuntu --iso ~/isos/ubuntu-24.04.iso --mem-mb 4096 --cpus 2
platform-dev linux vm run --name ubuntu   # later boots from the disk only
```

What `vm create` runs: `qemu-img create -f qcow2 <dir>/<name>.qcow2 <disk-gb>G`. `vm run` builds:

```sh
qemu-system-x86_64 -name <name> -m 4096 -smp 2 \
  -enable-kvm -cpu host \
  -drive file=<dir>/<name>.qcow2,if=virtio,format=qcow2 \
  [-cdrom <iso> -boot d] \
  -nic user,model=virtio-net-pci -display gtk
```

- `-enable-kvm -cpu host` is added only when `/dev/kvm` exists and is read/write; otherwise the
  CLI warns and falls back to `-cpu qemu64` (software emulation, slow).
- `--display gtk|sdl|none` (`none` for headless). `PLATFORM_DEV_VM_DIR` overrides the disk directory.
- Existing disks are never overwritten: `vm create` fails if `<name>.qcow2` exists.
- KVM setup: `ls -l /dev/kvm`, add your user to the `kvm` group (`sudo usermod -aG kvm $USER`,
  log out/in), enable VT-x/AMD-V in firmware.
- libvirt alternative: `sudo apt install virt-manager qemu-system-x86`, then `virsh list --all`.

## Flatpak

```sh
flatpak install flathub org.flatpak.Builder
flatpak-builder --force-clean --user --install build-dir manifest.yml com.example.App
flatpak run com.example.App
flatpak build-bundle repo com.example.App.flatpak com.example.App
```

A minimal manifest needs `app-id`, `runtime` (for example `org.freedesktop.Platform//24.08`),
`sdk`, `command`, `modules` (build steps) and `finish-args` (for example
`--share=network`, `--socket=wayland`, `--filesystem=home`).

## AppImage

```sh
# AppDir layout: AppRun (executable), app.desktop, app.png, usr/bin/app
appimagetool AppDir app-0.1.0-x86_64.AppImage
chmod +x app-0.1.0-x86_64.AppImage && ./app-0.1.0-x86_64.AppImage
```

`AppRun` should `exec` the binary relative to itself (`"$APPDIR/usr/bin/app" "$@"`). `appimagetool`
is a separate download; `platform-dev linux vm check` reports whether it is installed.

## systemd user units

```sh
mkdir -p ~/.config/systemd/user
cp deploy/app.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now app.service
systemctl --user status app.service
journalctl --user -u app.service -f
loginctl enable-linger "$USER"     # keep user units running without an active login
```

- `~/.config/systemd/user/*.service` and `.timer`; timers use `OnCalendar=` and `Persistent=true`.
- `systemctl --user list-timers` shows next/last run; `systemctl --user daemon-reload` after edits.

## Pitfalls

- **No `/dev/kvm`**: VMs will boot but are unusably slow; check group membership and BIOS
  virtualization. QEMU without KVM does not fail, it just crawls.
- **Flatpak sandbox**: a Flatpak app cannot see `~/.local/bin` or host services unless `finish-args`
  grant access (`--filesystem=home`, `--share=network`, `--talk-name=org.freedesktop.Flatpak`).
  A missing permission shows up as "file not found" inside the sandbox.
- **AppImage and FUSE**: without `libfuse2` an AppImage refuses to run; test with
  `./app.AppImage --appimage-extract-and-run`.
- **systemd user units need a user bus**: over bare SSH use `systemctl --user` with
  `XDG_RUNTIME_DIR=/run/user/$(id -u)` set; `loginctl enable-linger` keeps them alive after logout.
- **`vm run` without ISO**: installers only boot when `--iso` is passed; pass it for the first boot
  and omit it afterwards, or the installer starts again.
- **virtio disk in the guest installer**: attach `virtio-win.iso` for Windows guests or switch the
  disk bus to SATA in a custom qemu command.

## Verify

```sh
platform-dev linux vm check --json
platform-dev linux vm list --json
ls -l /dev/kvm
flatpak --version && flatpak-builder --version
systemctl --user status
```

## Related

- `platform-dev skill print windows` for Windows cross-builds inside the VM or under Wine.
- `platform-dev skill print android` for the Android emulator and adb.
- `platform-dev skill print apple` for iOS/macOS (requires a macOS host).
