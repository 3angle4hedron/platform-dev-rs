# Architecture

`platform-dev` is one Rust binary (library crate `platform_dev` + thin `src/main.rs`). It never
implements a platform runtime itself: it discovers the real SDK/tool binaries, calls them with
fixed argv through `std::process::Command`, and reports failure with an actionable message.

## Modules

| Module | Responsibility |
|---|---|
| `src/main.rs` | Parse args, dispatch, print `platform-dev: <message>` to stderr, exit with the error's code |
| `src/lib.rs` | Module wiring, `run(Cli)`, dispatch table, exit code constants through `tools` |
| `src/cli.rs` | clap derive definitions: `Cli`, `Command`, per-platform subcommand enums |
| `src/tools.rs` | `CliError { code, message }`, exit codes (1 fail, 2 usage, 3 unsupported), `which`, `first_existing`, `run_capture`, `run_inherit`, `run_inherit_in`, `run_text`, `display_path`, `shell_quote`/`format_command`, `kvm_available`, `safe_name`, `serial_args` |
| `src/android.rs` | `Sdk` resolution, tool lookup (adb, emulator, avdmanager, sdkmanager, NDK, build-tools, system images, scrcpy), AVD list/boot, adb devices/install/logcat/shot/shell, `ndk-env`, Gradle, scrcpy |
| `src/apple.rs` | Apple tool probe, macOS-only `xcrun simctl` wrappers, honest unsupported errors, SwiftUI/Swift/C scaffolds |
| `src/windows.rs` | rustup target/mingw/Wine/QEMU probe, `setup-gnu`, cargo cross build, Wine run |
| `src/linux.rs` | Linux tool probe, VM directory, `qemu-img create`, qemu-system argv builder and run |
| `src/doctor.rs` | `doctor` report (host + all four platforms), `targets` rows |
| `src/skill.rs` | `include_str!` of `skills/<platform>/SKILL.md`, `skill list`, `skill print` |

## Tool resolution

- **Android SDK root**: `--sdk` → `$PLATFORM_DEV_ANDROID_SDK` → `$ANDROID_HOME` →
  `$ANDROID_SDK_ROOT` → `~/Android/Sdk`.
  - `adb`: `$SDK/platform-tools/adb`, else `adb` on `PATH`.
  - `emulator`: `$SDK/emulator/emulator`, else `emulator` on `PATH`.
  - `avdmanager` / `sdkmanager`: `$SDK/cmdline-tools/latest/bin/`, other `cmdline-tools/*/bin/`
    (sorted, last wins), `$SDK/tools/bin/`, then `PATH`.
  - NDK: newest version directory under `$SDK/ndk` (numeric dot-version comparison).
  - Build-tools: newest version directory under `$SDK/build-tools`.
  - AVDs: `emulator -list-avds`; when the emulator binary is missing, `~/.android/avd/*.ini`.
- **Apple tools**: only probed on macOS (`cfg!(target_os = "macos")`). On other hosts `probe()`
  returns `available: false` with the reason and no tool paths; simulator commands return
  `CliError::unsupported` (exit 3) after printing the JSON object when `--json` is set.
- **Windows**: `rustup` from `PATH`, `rustup target list --installed` parsed for
  `x86_64-pc-windows-gnu`; `x86_64-w64-mingw32-gcc`, `x86_64-w64-mingw32-ld`, `wine`/`wine64`,
  `qemu-system-x86_64` from `PATH`. `ready` means rust target installed **and** mingw gcc present.
- **Linux**: `qemu-system-x86_64`, `qemu-img`, `virsh`, `flatpak`, `appimagetool`, `systemctl` from
  `PATH`; KVM available when `/dev/kvm` can be opened read/write. VM disks live in
  `$PLATFORM_DEV_VM_DIR` or `~/.local/share/platform-dev/vms`.

`which` checks that the candidate is a file with an execute bit on Unix. `first_existing` checks
explicit SDK paths first so a project-local SDK beats a distro binary.

## Data flow

```text
argv ──clap──▶ Cli ──run()──▶ module command ──Command::new(tool).args(fixed argv)──▶ OS tool
                                                  │
                                                  ├─ capture JSON/text ──▶ serde structs ──▶ stdout
                                                  └─ inherit stdio for interactive ops (shell, logcat -f, gradle, qemu, wine)
```

- `android boot` spawns the emulator detached from our stdio, then polls
  `adb -s emulator-<port> shell getprop sys.boot_completed` every 250 ms until `1`, timeout, or an
  early non-zero emulator exit (the emulator is killed on timeout).
- `android shot` attaches `adb exec-out screencap -p` stdout directly to a file (binary safe), checks
  the 8-byte PNG signature and removes the file on failure.
- `android ndk-env` maps a Rust target triple to the NDK clang wrapper prefix and API suffix,
  checks the wrapper exists under the newest NDK, and emits `CC_*`/`AR_*`/`RANLIB_*` (lowercase
  target) plus `CARGO_TARGET_*_LINKER` (uppercase).
- `linux vm run` builds argv with `-enable-kvm -cpu host` only when `kvm_available()`, otherwise
  `-cpu qemu64`, and prints a note that the VM is unaccelerated.
- `apple scaffold` writes complete files only when the destination does not exist, creating parent
  directories as needed.
- JSON outputs are `serde_json::to_string_pretty` of serializable structs (`AndroidInfo`,
  `AppleInfo`, `WindowsInfo`, `LinuxInfo`, `DoctorReport`, `TargetRow`, `NdkEnv`,
  `SimDevice`, `VmInfo`, `SkillRow`).

## Exit codes

| Code | Meaning |
|---|---|
| 0 | success |
| 1 | runtime failure (tool missing, tool exited non-zero, timeout, validation of an existing path) |
| 2 | usage error (unknown scaffold kind, invalid VM/project name, unknown AVD/target/platform) |
| 3 | not supported on this host (Apple simulator commands on Linux/Windows) |

## Adding a subcommand

1. Add the variant to `src/cli.rs` with doc comments (they become `--help` text).
2. Add a typed options struct in the platform module and a pure argv-builder function
   (`boot_args`, `install_args`, `logcat_args`, `cross_args`, `build_run_args`, ...).
3. Dispatch from `run()` in `src/lib.rs`.
4. Unit-test the argv builder and any parser with `#[cfg(test)]`; add an integration test in
   `tests/cli.rs` using a fake tool script in a temp dir.
5. Document the command in `README.md` and `docs/MANUAL.md`; update the matching
   `skills/<platform>/SKILL.md` (remember `skill print` embeds it).

## Adding a platform skill

Put `skills/<platform>/SKILL.md` in the repo, add a `BundledSkill` entry in `src/skill.rs`, and add
the platform to the install loop in `install.sh`. `skill_print_matches_shipped_skills` and
`shipped_skills_match_repo_files` enforce the frontmatter name and byte-for-byte parity.

## Tests

- Unit tests live beside the code: parsers (`parse_avds`, `parse_devices`, `parse_installed_targets`,
  `parse_sim_devices`), argv builders, name validation, version sorting, clap parsing.
- `tests/cli.rs` builds stub `sh` scripts in temp directories and drives the compiled binary:
  doctor/targets JSON, AVD listing and fallback, boot dry-run/wait/timeout, install/logcat/shell,
  screenshot PNG validation, NDK env and errors, Gradle/scrcpy, Apple unavailable paths on Linux,
  all four scaffolds, Windows setup/cross/Wine, Linux VM list/create/run/check, skill print/list.
  Every test uses its own temp directory keyed by test name + PID.
