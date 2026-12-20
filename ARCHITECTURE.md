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
| `src/apple.rs` | Apple tool probe, macOS-only `xcrun simctl` wrappers, honest unsupported errors, SwiftUI/Swift/C scaffolds, `apple vm` macOS QEMU orchestrator (OVMF/OpenCore/OSK/Apple image) and `apple cross` (osxcross) |
| `src/windows.rs` | rustup target/mingw/Wine/QEMU probe, `setup-gnu`, cargo cross build, Wine run, `windows vm` lifecycle (create/overlay metadata, qemu argv, detached run, list, stop, screenshot, share, guest-agent exec/smoke-test) |
| `src/linux.rs` | Linux tool probe (incl. docker + daemon), VM directory, `qemu-img create`, qemu-system argv builder and run, `linux container run|list|stop` docker sandboxes |
| `src/phone.rs` | Phone workflow: adb/scrcpy resolution (SDK → `~/.local/opt/scrcpy` → PATH), scrcpy version parse + old (1.25) warning, device scoring/pick (USB phone over wireless/headset/emulator), `phone devices|launch|mirror|reverse|screenshot|logcat|wireless-pair|install-apk` |
| `plugin/` | Lobotomy Labs plugin `phone`: `plugin.yaml`, `phone.py` (fixed-argv validation), `__init__.py` (`/phone` + `lobotomy phone`), `dashboard/` API + `/phone` page, `desktop/plugin.js` (native desktop page + sidebar row) |
| `src/vm.rs` | Shared VM store and lifecycle: `VmMeta` JSON, pidfile liveness, detached spawn, stop escalation, QMP screendump verification, size parsing, guest-exec polling |
| `src/qmp.rs` | QMP JSON client over `std::os::unix::net::UnixStream`: capabilities handshake, event skipping, request builders, reply/guest-status parsing, base64 decode |
| `src/doctor.rs` | `doctor` report (host + all four platforms, incl. docker/daemon), `targets` rows |
| `src/skill.rs` | `include_str!` of `skills/<platform>/SKILL.md`, `skill list`, `skill print`, `skill install` |

## Tool resolution

- **Android SDK root**: `--sdk` → `$PLATFORM_DEV_ANDROID_SDK` → `$ANDROID_HOME` →
  `$ANDROID_SDK_ROOT` → `~/Android/Sdk`.
  - `adb`: `$SDK/platform-tools/adb`, `~/.local/opt/scrcpy/adb`, else `adb` on `PATH`.
  - `scrcpy`: `$PLATFORM_DEV_SCRCPY`, `~/.local/opt/scrcpy/scrcpy`, else `scrcpy` on `PATH`;
    versions below 2.x warn on stderr (apt 1.25 breaks on Android 17).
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
- **Linux**: `qemu-system-x86_64`, `qemu-img`, `virsh`, `docker` (+ `docker info --format
  '{{.ServerVersion}}'` for the daemon), `flatpak`, `appimagetool`, `systemctl` from `PATH`; KVM
  available when `/dev/kvm` can be opened read/write. Linux VM disks live in
  `$PLATFORM_DEV_VM_DIR` or `~/.local/share/platform-dev/vms`.
- **VM roots**: Windows VMs in `$PLATFORM_DEV_WINDOWS_VM_DIR` or `~/vms/<name>/` (metadata
  `<name>.json`); macOS VMs in `$PLATFORM_DEV_MACOS_VM_DIR` or `~/vms/macos/<name>/`. `--dir`
  (create) / `--vm-dir` (lifecycle) override the directory per VM.
- **osxcross**: `--osxcross`, `$OSXCROSS_ROOT`, `$OSXCROSS`, `~/osxcross` (must have `bin/` and
  `SDK/`); SDK from `--sdk` or newest `MacOSX*.sdk`.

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
- `windows vm` / `apple vm` store one directory per VM with `<name>.json` metadata, qcow2 disk,
  `qemu.pid`, `qemu.log`, `qmp.sock` (and `qga.sock` for the guest agent). `run` spawns QEMU in
  its own process group with stdio redirected to the log, writes the pidfile, and fails with the
  log tail if QEMU exits within 400 ms. `list` scans one level of the VM root for metadata and
  checks pid liveness (Linux reads `/proc/<pid>/stat` so zombies count as dead). `stop` talks QMP
  `system_powerdown`, waits, then `kill -TERM`/`-KILL` as argv. `screenshot` connects to
  `qmp.sock`, sends `qmp_capabilities` + `screendump` (`format: png`), reads the file and checks
  the PNG magic. `exec`/`smoke-test` send `guest-exec`/`guest-exec-status` through QMP and decode
  base64 output; without a guest agent they return exit 1 with an honest message.
- `apple vm create` never downloads: `--image` (Apple recovery/installer), `--opencore` (qcow2) and
  the OSK (`--osk`/`$PLATFORM_DEV_OSK`) are user-supplied; OVMF is auto-detected in `/usr/share/OVMF`
  and the vars template is copied per VM so pflash writes stay local. `run` refuses when any of
  OpenCore/OSK/OVMF/KVM is missing; `--dry-run` prints the full argv (Penryn + `isa-applesmc` +
  pflash + OpenCore on ide.0 + virtio disk + optional install drive + VNC + QMP).
- `apple cross` resolves osxcross (`--osxcross`, `$OSXCROSS_ROOT`, `$OSXCROSS`, `~/osxcross`) and
  the SDK, then runs `cargo build --target TRIPLE` with `CC_*`/`CXX_*`/linker/`SDKROOT` env from
  the wrappers (`o64-clang`/`oa64-clang`); missing toolchain exits 1 with setup steps.
- `linux container` forwards argv to `docker run --rm ...`, `docker ps -a` and `docker stop`;
  `--cmd` is split quote-aware in Rust and never passed to a shell.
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
- `rattle/` holds the pure device-selection decision core (parse `adb devices -l`, device
  score, default pick) in Rattle's Rust dialect, a pure-Rust twin that calls the crate's own
  `parse_devices` / `device_score` / `pick_device`, golden vectors and `check.sh` (selftest,
  vectors, differential sweep). See [rattle/README.md](rattle/README.md).
