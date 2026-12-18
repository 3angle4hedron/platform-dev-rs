# Security

## What `platform-dev` runs

`platform-dev` is a local developer tool. It executes the platform tools installed on the host with
fixed argv through `std::process::Command`:

| Tool | Invoked by |
|---|---|
| `adb`, `emulator` | `android` commands (from the Android SDK or `PATH`) |
| `avdmanager`, `sdkmanager` | only reported by `doctor`/`targets`; never executed by this CLI |
| `./gradlew` (project script), `scrcpy` | `android gradle`, `android scrcpy` |
| `xcrun`, `open`, `xcodebuild`, `xcode-select` | `apple` commands on macOS only |
| `rustup`, `cargo`, `x86_64-w64-mingw32-gcc`, `wine` | `windows` commands |
| `qemu-img`, `qemu-system-x86_64`, `virsh` | `linux vm` commands |

- **No shell interpolation.** User input is passed as separate argv entries; the CLI never builds an
  `sh -c` string. `shell_quote`/`format_command` are display-only for `--dry-run` output.
- **No network access.** The crate has no HTTP client and makes no outbound connections.
- **No secrets.** It does not read environment keys, tokens or credential files, and prints no
  environment contents.
- **Writes are narrow.** `android shot` writes the one PNG path you pass (and removes it on
  failure); `apple scaffold` writes only inside `--out` and refuses to overwrite existing files;
  `linux vm create` writes `<VM_DIR>/<name>.qcow2` only after validating the name
  (`[A-Za-z0-9._-]`, no leading dot or dash, no path separators) and refuses an existing disk;
  `windows setup-gnu --install` runs `rustup target add x86_64-pc-windows-gnu`.
- **`--dry-run`** exists on every state-changing command (`android boot`, `android gradle`,
  `android scrcpy`, `windows setup-gnu --install`, `windows cross`, `windows run-wine`,
  `linux vm create`, `linux vm run`) and prints the command without executing it.

## Paths it reads

- Android SDK under `--sdk` / `$PLATFORM_DEV_ANDROID_SDK` / `$ANDROID_HOME` / `$ANDROID_SDK_ROOT` /
  `~/Android/Sdk`, and `~/.android/avd/*.ini` when the emulator binary is absent.
- `~/.local/share/platform-dev/vms` (or `$PLATFORM_DEV_VM_DIR`) for qcow2 disk listings.
- Paths explicitly passed as arguments (APK, ISO, .app, .exe, scaffold `--out`).
- `PATH` for tool lookup, `HOME`/`USERPROFILE` for the default SDK/AVD/VM locations.

It does not read browser data, chat logs, SSH keys, wallet files or other user documents.

## Privileges

No sudo, no system service installs, no kernel modules, no firewall or network configuration. KVM
use only checks whether `/dev/kvm` is readable/writable by the current user; fixing permissions is
left to the user (`usermod -aG kvm $USER`).

## Untrusted projects

`android gradle` runs the project's own `./gradlew`, `windows cross` runs `cargo build` (which runs
build scripts), and `apple scaffold` only writes text files. Treat a project directory as code you
chose to execute — the same as running those build tools directly.

## Reporting

Open a private security advisory on the GitHub repository
(`hunterlaidlawwork/platform-dev-rs`) with the version, host OS, command line and observed
behaviour. Do not include secrets or personal paths in the report.
