# platform-dev-rs v0.3.0

One Rust CLI and five Hermes skills for developing and emulating on Android, Apple (iOS/macOS),
Windows and Linux — now with the all-hardware release playbook baked in.

## Highlights

- **All-hardware release skill** — `skills/all-hardware-release/SKILL.md`
  (`platform-dev-all-hardware-release`): target triples, runner labels, build commands and
  artifact names for eleven targets; free Apple runner facts (ad-hoc signing, simulator apps need
  no signing, no paid account); runtime tests on real surfaces (Xvfb, adb install + screencap +
  logcat portrait/landscape, QEMU Windows VM smoke test, `simctl boot/install/launch/screenshot`);
  verification checklist (SHA256SUMS, tag == `Cargo.toml`, stack-sync, every version ships
  verified); pitfalls (glutin/glow + rfd on iOS, keyring per-target features, NDK env, Windows
  console subsystem, arm64 runner labels, exit codes); minimal copy-paste workflow.
- **`platform-dev skill install [platform] [--dry-run] [--json]`** — copies the embedded skills
  to `~/.agents/skills/engineering/platform-dev/<name>/SKILL.md` (or `$SKILLS_DIR`), idempotent
  and safe to rerun.
- **Five skills in `platform-dev skill list`** — Android, Apple, Windows, Linux and
  all-hardware-release, all printed by `skill print` from the embedded copies.
- **Install script** — `install.sh` copies all five skills; the CI parity loop checks all five.

## Verify

```sh
cargo test --locked                                  # 48 unit + 23 integration
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --document-private-items
cargo build --release --locked
platform-dev --version && platform-dev doctor && platform-dev skill list
platform-dev skill install --json                    # five rows, installed/unchanged
```
