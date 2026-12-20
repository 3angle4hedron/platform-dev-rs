# platform-dev-rs v0.4.0

One Rust CLI and five Lobotomy Labs skills for developing and emulating on Android, Apple (iOS/macOS),
Windows and Linux — now with a phone workflow for mirroring and driving a real Android phone from
the desktop.

## Highlights

- **`platform-dev phone`** — `devices`, `launch` (starts the app, adb-reverses the gateway port,
  mirrors with scrcpy), `mirror`, `reverse`, `screenshot`, `logcat`, `wireless-pair`,
  `install-apk`. Fixed argv only; no shell.
- **scrcpy 2+ resolution** — `$PLATFORM_DEV_SCRCPY`, `~/.local/opt/scrcpy/scrcpy`, then PATH; warns
  when the scrcpy is older than 2.x (apt 1.25 fails on Android 17 with `SurfaceControl.createDisplay`).
  `adb` resolves SDK platform-tools, `~/.local/opt/scrcpy/adb`, then PATH.
- **Default phone selection** — explicit `--serial`, else the best usable phone: USB over wireless,
  phone over Quest/Oculus headset or emulator. `phone devices` marks the default.
- **Lobotomy Labs plugin `phone`** — `/phone ...`, `lobotomy phone ...`, dashboard routes
  `/api/plugins/phone/*`, `/phone` page with a sidebar entry and a native desktop plugin.
  `install.sh` installs and enables it.
- **Skill, docs, tests** — Android skill phone workflow; README, MANUAL, ARCHITECTURE and
  `stack-part.json` updated; 52 unit + 25 integration tests with mock adb/scrcpy scripts; plugin
  unit tests (`plugin/tests/test_phone.py`).

## Verify

```sh
cargo test --locked                                  # 52 unit + 25 integration
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --document-private-items
cargo build --release --locked
platform-dev --version && platform-dev phone devices
platform-dev phone launch --dry-run
```
