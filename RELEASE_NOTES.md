# platform-dev-rs v0.2.0

One Rust CLI and four Hermes skills for developing and emulating on Android, Apple (iOS/macOS),
Windows and Linux — now with real emulator/VM orchestration in Rust.

## Highlights

- **Windows VM lifecycle** — `platform-dev windows vm create|run|list|stop|screenshot|share|exec|smoke-test`:
  fresh ISO disks or qcow2 overlays (base untouched), metadata JSON, detached run with pidfile/log,
  q35 + KVM + disk + NIC + USB/audio + QMP argv, QMP `screendump` PNG screenshots, graceful QMP
  `system_powerdown` stop, `-virtfs` share with Windows-side notes, and guest-agent `exec` /
  `smoke-test` (honest "not available without guest agent" when no agent is configured).
- **QMP client in Rust** — newline JSON over a Unix socket (`std::os::unix::net::UnixStream`):
  handshake, events, screendump, powerdown, guest-exec with base64 output.
- **macOS VM orchestrator** — `platform-dev apple vm create|run|list|stop|screenshot`: honest
  QEMU/KVM argv around your own Apple image + OpenCore + OSK + OVMF (never downloads; errors when
  anything is missing; Apple licence note). `platform-dev apple cross` drives osxcross cargo
  builds for x86_64/aarch64 macOS when an Apple SDK and osxcross are present.
- **Linux Docker sandboxes** — `platform-dev linux container run|list|stop` with fixed argv;
  quote-aware `--cmd` splitting that never touches a shell.
- **Doctor** — reports adb/emulator, qemu-system/qemu-img, KVM, docker CLI + daemon version,
  wine/mingw, Xcode and packaging tools honestly.
- **Skills** — all four skills updated with the new commands (`platform-dev skill print
  android|apple|windows|linux`).

## Proof

A Windows 11 Tiny image was booted through a platform-dev-rs-created overlay (`windows vm create
--qcow2 ... --disk-bus ide --vnc-port 5909`, `windows vm run --headless`), captured with
`windows vm screenshot` via QMP (1024x768 PNG showing the Windows desktop) and stopped cleanly
with QMP `system_powerdown` (12 s). Android AVD `lb33` booted headless, screenshot saved, an APK
installed via `android install`; `linux container run --image postgres:17-alpine -- postgres
--version` printed PostgreSQL 17.12. Details in
`hermes-mobile/incoming/platform-emulators/PLATFORM-EMULATORS.md`.

## Verify

```sh
cargo test --locked                                  # 47 unit + 22 integration
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --document-private-items
cargo build --release --locked
platform-dev --version && platform-dev doctor && platform-dev skill list
```
