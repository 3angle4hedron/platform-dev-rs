# Contributing

## Gates

A change is ready when all of these pass on a clean checkout:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --document-private-items
cargo build --release --locked
sh -n install.sh && sh -n examples/demo.sh
sh examples/demo.sh
cargo deny check          # optional locally, runs in CI
```

CI runs the same list (`.github/workflows/ci.yml`) plus `cargo audit`
(`.github/workflows/audit.yml`).

## Rules that keep the tool honest

- **Never claim a platform works on a host where it cannot.** Apple simulator commands on
  non-macOS return exit 3 with the reason; `doctor` and `targets` report `available: false`.
- **Never invent tool availability.** Report paths only when they exist; `missing` otherwise, with
  the install hint from a real package name.
- **Fixed argv only.** Use `Command::new(...).args(...)`; no shell strings, no interpolation of
  user input into `sh -c`. Human-readable command lines are for display only (`format_command`).
- **Never silently overwrite.** `apple scaffold` refuses existing files; `linux vm create` refuses
  an existing disk; `--dry-run` prints without touching anything.
- **Money/time safety**: nothing here spends money or calls the network. Do not add network calls
  without a clear opt-in flag and a documented reason.
- **Keep skills and CLI in sync.** Edit `skills/<platform>/SKILL.md`, not a copy; the binary embeds
  it with `include_str!` and `skill print` must match byte for byte.

## Shipped files stay public-safe

- No personal home paths: use `~`, `$HOME` or `/home/<user>/...` placeholders in docs.
- No personal handle outside `github.com/<owner>/<repo>` links.
- No credentials, tokens, machine-specific hostnames or private project names in code, tests or
  docs.
- Integration notes for the Rust Hermes app live in that app's repo, not here.

## Tests

- Unit tests live next to the code for parsers and argv builders.
- `tests/cli.rs` drives the built binary using stub `sh` scripts (`adb`, `emulator`, `rustup`,
  `x86_64-w64-mingw32-gcc`, `wine`, `scrcpy`, `qemu-img`, `qemu-system-x86_64`) placed in a temp
  directory and a fake Android SDK tree. Tests must pass without a device, emulator, Xcode, Wine
  install or network.
- Always set `PLATFORM_DEV_ANDROID_SDK` (or `--sdk`) and `PLATFORM_DEV_VM_DIR` in tests so the
  real host's SDK/VM state never leaks in.
- Keep tests deterministic: build the "ready" and "not ready" cases from different stub scripts
  rather than depending on what is installed on the test machine.

## Style

- Rust 2021, `rustfmt` with `max_width = 120`, clippy clean at `-D warnings`.
- Errors are `CliError` values with the right exit code (`failed`, `usage`, `unsupported`); command
  functions return `Result<(), CliError>` and print user output themselves.
- Prefer pure helper functions (`*_args`, `parse_*`, `validate_*`) so each behaviour is unit-testable.

## Docs

A new command or flag updates `README.md`, `docs/MANUAL.md` and the platform `SKILL.md`. A new
platform adds `stack-part.json` `interfaces.cli` too.
