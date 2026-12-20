//! Command-line surface for `platform-dev` (clap derive).

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Develop, build and emulate apps on Android, Apple (iOS/macOS), Windows and Linux.
///
/// Runs the host tools that are actually installed (adb, emulator, xcrun, rustup, wine, qemu)
/// and says so plainly when a platform needs another host (Apple tools need macOS).
#[derive(Debug, Parser)]
#[command(name = "platform-dev", version, about, long_about = None, propagate_version = true)]
pub struct Cli {
    /// Android SDK root (default: $PLATFORM_DEV_ANDROID_SDK, $ANDROID_HOME, $ANDROID_SDK_ROOT, ~/Android/Sdk)
    #[arg(long, global = true, value_name = "DIR")]
    pub sdk: Option<PathBuf>,

    /// Print machine-readable JSON where the command supports it
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Report which platform tools and SDKs are installed on this host
    Doctor,
    /// Show each platform and whether its toolchain is usable on this host
    Targets,
    /// Android: AVDs, emulator, adb, NDK cross-compile, Gradle and scrcpy
    Android {
        #[command(subcommand)]
        cmd: AndroidCmd,
    },
    /// Apple: Xcode/simctl checks on macOS; Swift and C scaffolding works on any host
    Apple {
        #[command(subcommand)]
        cmd: AppleCmd,
    },
    /// Windows: GNU cross-compile setup, cross build and Wine run
    Windows {
        #[command(subcommand)]
        cmd: WindowsCmd,
    },
    /// Linux: QEMU/KVM VM helper and host tool inventory
    Linux {
        #[command(subcommand)]
        cmd: LinuxCmd,
    },
    /// Phone: use a real Android phone from the desktop (adb + scrcpy, app launch, reverse, pair)
    Phone {
        #[command(subcommand)]
        cmd: PhoneCmd,
    },
    /// Bundled dev skills — list them or print one for a platform
    Skill {
        #[command(subcommand)]
        cmd: SkillCmd,
    },
}

#[derive(Debug, Subcommand)]
pub enum AndroidCmd {
    /// List Android Virtual Devices (emulator -list-avds, with ~/.android/avd fallback)
    ListAvds,
    /// List adb devices (adb devices -l)
    Devices,
    /// Boot an AVD with the Android emulator and wait for sys.boot_completed
    Boot {
        /// AVD name as shown by `android list-avds`
        avd: String,
        /// Run without a window (-no-window, gpu swiftshader_indirect)
        #[arg(long)]
        headless: bool,
        /// Cold boot (-no-snapshot instead of -no-snapshot-save)
        #[arg(long)]
        cold: bool,
        /// Emulator console port; serial becomes `emulator-<port>`
        #[arg(long, default_value_t = 5554)]
        port: u16,
        /// Seconds to wait for sys.boot_completed
        #[arg(long, default_value_t = 180)]
        wait: u64,
        /// Emulator GPU mode (-gpu); default: swiftshader_indirect when headless, otherwise auto
        #[arg(long)]
        gpu: Option<String>,
        /// Print the emulator command instead of starting it
        #[arg(long)]
        dry_run: bool,
    },
    /// Install an APK on a device or emulator (adb install -r)
    Install {
        /// APK path
        apk: PathBuf,
        /// Device serial (adb -s); default device when omitted
        #[arg(long, short)]
        serial: Option<String>,
        /// Do not pass -r (keep app data only if adb allows the install)
        #[arg(long)]
        no_reinstall: bool,
    },
    /// Dump or follow logcat (adb logcat -d -t N, or -f for follow)
    Logcat {
        /// Device serial (adb -s)
        #[arg(long, short)]
        serial: Option<String>,
        /// Number of lines to dump when not following
        #[arg(long, default_value_t = 200)]
        lines: u64,
        /// Tag filter (adb logcat -s TAG)
        #[arg(long)]
        tag: Option<String>,
        /// Stream new lines instead of dumping
        #[arg(long)]
        follow: bool,
        /// Clear the log buffer first (adb logcat -c)
        #[arg(long)]
        clear: bool,
    },
    /// Save a PNG screenshot with `adb exec-out screencap -p`
    Shot {
        /// Output PNG path
        #[arg(long, short, default_value = "screenshot.png")]
        out: PathBuf,
        /// Device serial (adb -s)
        #[arg(long, short)]
        serial: Option<String>,
    },
    /// Run a command on the device (adb shell)
    Shell {
        /// Device serial (adb -s)
        #[arg(long, short)]
        serial: Option<String>,
        /// Command and arguments, passed to adb shell as argv
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        command: Vec<String>,
    },
    /// Print NDK cross-compile environment exports for a Rust Android target
    NdkEnv {
        /// Rust target triple
        #[arg(long, short, default_value = "aarch64-linux-android")]
        target: String,
        /// Android API level for the NDK clang wrapper (for example 26)
        #[arg(long, default_value_t = 26)]
        api: u32,
    },
    /// Build an Android project with its Gradle wrapper (./gradlew)
    Gradle {
        /// Project directory holding ./gradlew (default: current directory)
        #[arg(long)]
        dir: Option<PathBuf>,
        /// Explicit Gradle task (overrides --release)
        #[arg(long)]
        task: Option<String>,
        /// Run assembleRelease instead of assembleDebug
        #[arg(long)]
        release: bool,
        /// Print the gradlew command instead of running it
        #[arg(long)]
        dry_run: bool,
    },
    /// Mirror and control a device with scrcpy
    Scrcpy {
        /// Device serial (scrcpy -s)
        #[arg(long, short)]
        serial: Option<String>,
        /// Extra scrcpy arguments after `--`
        #[arg(last = true)]
        extra: Vec<String>,
        /// Print the scrcpy command instead of running it
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum PhoneCmd {
    /// List attached phones/devices and mark the default one
    Devices,
    /// Start an app (default ai.lobotomy.mobile), reverse the gateway port and mirror with scrcpy
    Launch {
        /// Android package to start
        #[arg(long, default_value = "ai.lobotomy.mobile")]
        app: String,
        /// Device serial (adb -s / scrcpy -s); default: first usable phone
        #[arg(long, short)]
        serial: Option<String>,
        /// scrcpy --max-size value
        #[arg(long, default_value_t = 1024)]
        max_size: u32,
        /// scrcpy --window-title value
        #[arg(long, default_value = "Lobotomy Labs Agent (Android)")]
        window_title: String,
        /// Start the app but do not open scrcpy
        #[arg(long)]
        no_mirror: bool,
        /// Skip `adb reverse tcp:9120 tcp:9120`
        #[arg(long)]
        no_reverse: bool,
        /// Host port to reverse to the phone for the gateway
        #[arg(long, default_value_t = 9120)]
        gateway_port: u16,
        /// Print the commands instead of running them
        #[arg(long)]
        dry_run: bool,
        /// Extra scrcpy arguments after `--`
        #[arg(last = true)]
        extra: Vec<String>,
    },
    /// Mirror the phone with scrcpy (prefers scrcpy 2+ in ~/.local/opt/scrcpy)
    Mirror {
        /// Device serial
        #[arg(long, short)]
        serial: Option<String>,
        /// scrcpy --max-size value
        #[arg(long, default_value_t = 1024)]
        max_size: u32,
        /// scrcpy --window-title value
        #[arg(long, default_value = "Lobotomy Labs Agent (Android)")]
        window_title: String,
        /// Print the scrcpy command instead of running it
        #[arg(long)]
        dry_run: bool,
        /// Extra scrcpy arguments after `--`
        #[arg(last = true)]
        extra: Vec<String>,
    },
    /// Reverse a phone TCP port to this host (default 9120: the Lobotomy Labs gateway)
    Reverse {
        /// Host/phone port
        #[arg(long, default_value_t = 9120)]
        port: u16,
        /// Device serial
        #[arg(long, short)]
        serial: Option<String>,
        /// Remove the reverse rule instead of adding it
        #[arg(long)]
        remove: bool,
        /// List active reverse rules
        #[arg(long)]
        list: bool,
    },
    /// Save a PNG screenshot from the phone
    Screenshot {
        /// Output PNG path
        #[arg(long, short, default_value = "phone-screenshot.png")]
        out: PathBuf,
        /// Device serial
        #[arg(long, short)]
        serial: Option<String>,
    },
    /// Dump or follow logcat from the phone
    Logcat {
        /// Device serial
        #[arg(long, short)]
        serial: Option<String>,
        /// Number of lines to dump when not following
        #[arg(long, default_value_t = 200)]
        lines: u64,
        /// Tag filter (adb logcat -s TAG)
        #[arg(long)]
        tag: Option<String>,
        /// Stream new lines instead of dumping
        #[arg(long)]
        follow: bool,
        /// Clear the log buffer first
        #[arg(long)]
        clear: bool,
    },
    /// Pair with Android 11+ wireless debugging (adb pair, optional --connect)
    WirelessPair {
        /// Pairing address ip:port from the phone dialog
        address: String,
        /// Six-digit pairing code
        code: String,
        /// Connect address ip:port from the Wireless debugging screen (different port)
        #[arg(long)]
        connect: Option<String>,
    },
    /// Install an APK on the phone (adb install -r)
    InstallApk {
        /// APK path
        apk: PathBuf,
        /// Device serial
        #[arg(long, short)]
        serial: Option<String>,
        /// Do not pass -r
        #[arg(long)]
        no_reinstall: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum AppleCmd {
    /// iOS Simulator control through `xcrun simctl` (macOS host only)
    Sim {
        #[command(subcommand)]
        cmd: AppleSimCmd,
    },
    /// Check for Xcode, xcodebuild, xcrun, simctl, swift and codesign on this host
    Check,
    /// Write a SwiftUI/C project scaffold (works on Linux too; build it on macOS)
    Scaffold {
        /// ios-swiftui | macos-swiftui | swift-cli | c
        kind: String,
        /// Project name (letters, digits, underscore; starts with a letter)
        name: String,
        /// Output directory (created if missing; existing files are never overwritten)
        #[arg(long, default_value = ".")]
        out: PathBuf,
    },
    /// macOS VM orchestrator: QEMU/KVM + OVMF + OpenCore around your own Apple image (downloads nothing)
    Vm {
        #[command(subcommand)]
        cmd: AppleVmCmd,
    },
    /// Cross-compile for macOS with osxcross when an Apple SDK and osxcross are present
    Cross {
        /// Cargo project directory (default: current directory)
        #[arg(long)]
        dir: Option<PathBuf>,
        /// Build with --release
        #[arg(long)]
        release: bool,
        /// Rust target triple
        #[arg(long, default_value = "x86_64-apple-darwin")]
        target: String,
        /// MacOSX*.sdk directory (default: newest under `<osxcross>/SDK`)
        #[arg(long)]
        sdk: Option<PathBuf>,
        /// osxcross root (default: $OSXCROSS_ROOT, $OSXCROSS, ~/osxcross)
        #[arg(long)]
        osxcross: Option<PathBuf>,
        /// Print the cargo command and environment instead of running it
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum AppleVmCmd {
    /// Create a macOS VM directory + disk (you supply the Apple image; OpenCore optional until run)
    Create {
        /// VM name ([A-Za-z0-9._-], no leading dot or dash)
        #[arg(long)]
        name: String,
        /// macOS installer/recovery image you provide (Apple licence; nothing is downloaded)
        #[arg(long)]
        image: PathBuf,
        /// OpenCore boot image (qcow2, e.g. from docker-osx/osx-KVM)
        #[arg(long)]
        opencore: Option<PathBuf>,
        /// OVMF code firmware (default: auto-detected in /usr/share/OVMF)
        #[arg(long)]
        ovmf_code: Option<PathBuf>,
        /// OVMF vars template (copied per VM at create)
        #[arg(long)]
        ovmf_vars: Option<PathBuf>,
        /// Memory size (for example 8G or 8192M)
        #[arg(long, default_value = "8G")]
        mem: String,
        /// vCPUs
        #[arg(long, default_value_t = 4)]
        cpus: u32,
        /// Disk size (for example 64G)
        #[arg(long, default_value = "64G")]
        disk: String,
        /// VM directory (default: `~/vms/macos/<name>`)
        #[arg(long)]
        dir: Option<PathBuf>,
        /// Print the qemu-img command instead of running it
        #[arg(long)]
        dry_run: bool,
    },
    /// Boot a macOS VM with QEMU/KVM (needs OpenCore, OVMF, OSK and KVM)
    Run {
        /// VM name created by `apple vm create`
        #[arg(long)]
        name: String,
        /// Attach the installer/recovery image as an extra install drive for this boot
        #[arg(long)]
        install: bool,
        /// Headless VNC display (127.0.0.1:5901)
        #[arg(long)]
        headless: bool,
        /// Apple SMC OSK string (default: $PLATFORM_DEV_OSK)
        #[arg(long)]
        osk: Option<String>,
        /// OpenCore image override (if not stored in metadata)
        #[arg(long)]
        opencore: Option<PathBuf>,
        /// VM directory override (if created outside ~/vms/macos)
        #[arg(long)]
        vm_dir: Option<PathBuf>,
        /// Print the qemu-system-x86_64 command instead of running it
        #[arg(long)]
        dry_run: bool,
    },
    /// List macOS VMs (metadata + running state via pidfile)
    List,
    /// Stop a macOS VM (QMP system_powerdown, then SIGTERM/SIGKILL)
    Stop {
        /// VM name
        #[arg(long)]
        name: String,
        /// Skip graceful shutdown and send SIGKILL
        #[arg(long)]
        force: bool,
        /// VM directory override
        #[arg(long)]
        vm_dir: Option<PathBuf>,
    },
    /// Save a PNG screenshot through QMP screendump
    Screenshot {
        /// VM name
        #[arg(long)]
        name: String,
        /// Output PNG path
        #[arg(long)]
        out: PathBuf,
        /// VM directory override
        #[arg(long)]
        vm_dir: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum AppleSimCmd {
    /// List simulator devices (`xcrun simctl list devices --json`)
    List {
        /// Only list available devices
        #[arg(long)]
        available: bool,
    },
    /// Boot a simulator by UDID
    Boot {
        /// Simulator UDID
        udid: String,
        /// Wait until the simulator has booted (`simctl bootstatus -b`)
        #[arg(long)]
        wait: bool,
        /// Open the Simulator app after booting
        #[arg(long)]
        open: bool,
    },
    /// Save a screenshot from a booted simulator (`simctl io <udid> screenshot FILE`)
    Screenshot {
        /// Output PNG path
        out: PathBuf,
        /// Simulator UDID (default: booted)
        #[arg(long)]
        udid: Option<String>,
    },
    /// Install a built .app into a simulator
    Install {
        /// Path to the .app bundle
        app: PathBuf,
        /// Simulator UDID (default: booted)
        #[arg(long)]
        udid: Option<String>,
    },
    /// Launch a bundle identifier in a simulator
    Launch {
        /// Bundle identifier (for example com.example.app)
        bundle: String,
        /// Simulator UDID (default: booted)
        #[arg(long)]
        udid: Option<String>,
    },
    /// Shut down one simulator or all booted ones
    Shutdown {
        /// Simulator UDID (default: all)
        #[arg(long)]
        udid: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum WindowsCmd {
    /// Check the x86_64-pc-windows-gnu setup (rustup target, mingw linker, Wine, QEMU)
    SetupGnu {
        /// Run `rustup target add x86_64-pc-windows-gnu` when the target is missing
        #[arg(long)]
        install: bool,
        /// Print the rustup command instead of running it
        #[arg(long)]
        dry_run: bool,
    },
    /// Cross-compile a Rust project for x86_64-pc-windows-gnu
    Cross {
        /// Cargo project directory (default: current directory)
        #[arg(long)]
        dir: Option<PathBuf>,
        /// Build with --release
        #[arg(long)]
        release: bool,
        /// Print the cargo command instead of running it
        #[arg(long)]
        dry_run: bool,
    },
    /// Run a Windows .exe on this host with Wine
    RunWine {
        /// Path to the .exe
        exe: PathBuf,
        /// Arguments passed to the .exe after `--`
        #[arg(last = true)]
        args: Vec<String>,
        /// Print the wine command instead of running it
        #[arg(long)]
        dry_run: bool,
    },
    /// QEMU/KVM Windows VM lifecycle (create, run, list, stop, screenshot, share, exec)
    Vm {
        #[command(subcommand)]
        cmd: WindowsVmCmd,
    },
}

#[derive(Debug, Subcommand)]
pub enum WindowsVmCmd {
    /// Create a VM directory, qcow2 disk (fresh or overlay on --qcow2) and metadata JSON
    Create {
        /// VM name ([A-Za-z0-9._-], no leading dot or dash)
        #[arg(long)]
        name: String,
        /// Windows installer ISO (fresh blank disk)
        #[arg(long)]
        iso: Option<PathBuf>,
        /// Base qcow2 to overlay (base stays untouched; new overlay disk in the VM dir)
        #[arg(long)]
        qcow2: Option<PathBuf>,
        /// Memory size (for example 4G or 4096M)
        #[arg(long, default_value = "4G")]
        mem: String,
        /// vCPUs
        #[arg(long, default_value_t = 4)]
        cpus: u32,
        /// Disk size (for example 40G)
        #[arg(long, default_value = "40G")]
        disk: String,
        /// Display backend stored in metadata: vnc | gtk | none
        #[arg(long, default_value = "vnc")]
        display: String,
        /// VNC port (5900..5999; 5901 = display :1)
        #[arg(long, default_value_t = 5901)]
        vnc_port: u16,
        /// Disk bus: virtio (default) or ide (for images without virtio drivers)
        #[arg(long, default_value = "virtio")]
        disk_bus: String,
        /// VM directory (default: `~/vms/<name>`)
        #[arg(long)]
        dir: Option<PathBuf>,
        /// Print the qemu-img command instead of creating anything
        #[arg(long)]
        dry_run: bool,
    },
    /// Start a VM detached: q35 + KVM + disk + NIC + USB/audio + QMP (pidfile + log)
    Run {
        /// VM name created by `windows vm create`
        #[arg(long)]
        name: String,
        /// Headless VNC display instead of the metadata display
        #[arg(long)]
        headless: bool,
        /// Forward host 127.0.0.1:PORT to guest RDP 3389
        #[arg(long)]
        port: Option<u16>,
        /// Attach the virtio-serial guest agent channel (org.qemu.guest_agent.0)
        #[arg(long)]
        guest_agent: bool,
        /// VM directory override (if created outside ~/vms)
        #[arg(long)]
        vm_dir: Option<PathBuf>,
        /// Print the qemu-system-x86_64 command instead of starting it
        #[arg(long)]
        dry_run: bool,
    },
    /// List Windows VMs with metadata and running state
    List,
    /// Stop a VM: graceful ACPI powerdown via QMP, then SIGTERM, then SIGKILL
    Stop {
        /// VM name
        #[arg(long)]
        name: String,
        /// Skip graceful shutdown and send SIGKILL
        #[arg(long)]
        force: bool,
        /// VM directory override
        #[arg(long)]
        vm_dir: Option<PathBuf>,
    },
    /// Save a PNG screenshot through QMP screendump
    Screenshot {
        /// VM name
        #[arg(long)]
        name: String,
        /// Output PNG path
        #[arg(long)]
        out: PathBuf,
        /// VM directory override
        #[arg(long)]
        vm_dir: Option<PathBuf>,
    },
    /// Export a host directory to the VM with -virtfs (mount_tag=share)
    Share {
        /// VM name
        #[arg(long)]
        name: String,
        /// Host directory to share
        #[arg(long)]
        dir: PathBuf,
        /// VM directory override
        #[arg(long)]
        vm_dir: Option<PathBuf>,
    },
    /// Run a Windows executable in the guest via qemu-guest-agent (needs --guest-agent)
    Exec {
        /// VM name
        #[arg(long)]
        name: String,
        /// Windows path of the executable (for example C:\\tools\\app.exe)
        #[arg(long)]
        exe: String,
        /// Seconds to wait for the guest process
        #[arg(long, default_value_t = 30)]
        timeout: u64,
        /// VM directory override
        #[arg(long)]
        vm_dir: Option<PathBuf>,
        /// Arguments passed to the executable after `--`
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Run an executable in the guest and assert exit code 0 (needs qemu-guest-agent)
    SmokeTest {
        /// VM name
        #[arg(long)]
        name: String,
        /// Windows path of the executable
        #[arg(long)]
        exe: String,
        /// Seconds to wait for the guest process
        #[arg(long, default_value_t = 30)]
        timeout: u64,
        /// VM directory override
        #[arg(long)]
        vm_dir: Option<PathBuf>,
        /// Arguments passed to the executable after `--`
        #[arg(last = true)]
        args: Vec<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum LinuxCmd {
    /// QEMU/KVM virtual machine helper
    Vm {
        #[command(subcommand)]
        cmd: LinuxVmCmd,
    },
    /// Docker distro sandbox: run, list and stop containers
    Container {
        #[command(subcommand)]
        cmd: LinuxContainerCmd,
    },
}

#[derive(Debug, Subcommand)]
pub enum LinuxContainerCmd {
    /// Run a container (docker run --rm [--name N] [--detach] IMAGE [CMD...])
    Run {
        /// Docker image (for example ubuntu:24.04)
        #[arg(long)]
        image: String,
        /// Container name (--name)
        #[arg(long)]
        name: Option<String>,
        /// Run detached (docker run -d)
        #[arg(long)]
        detach: bool,
        /// Command string split quote-aware into argv (never passed to a shell)
        #[arg(long)]
        cmd: Option<String>,
        /// Command and arguments as argv after `--` (overrides --cmd)
        #[arg(last = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// List containers (docker ps -a)
    List,
    /// Stop a container (docker stop NAME)
    Stop {
        /// Container name
        #[arg(long)]
        name: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum LinuxVmCmd {
    /// List qcow2 disks in the VM directory, libvirt domains and host tools
    List,
    /// Create a qcow2 disk for a VM (qemu-img create)
    Create {
        /// VM name ([A-Za-z0-9._-], no leading dot or dash)
        #[arg(long)]
        name: String,
        /// Installer ISO or image to attach when the VM first boots
        #[arg(long)]
        iso: PathBuf,
        /// Disk size in GiB
        #[arg(long, default_value_t = 32)]
        disk_gb: u32,
        /// Memory in MiB for the printed run command
        #[arg(long, default_value_t = 4096)]
        mem_mb: u32,
        /// vCPUs for the printed run command
        #[arg(long, default_value_t = 2)]
        cpus: u32,
        /// Print the qemu-img command instead of running it
        #[arg(long)]
        dry_run: bool,
    },
    /// Boot a VM with qemu-system-x86_64 (-enable-kvm when /dev/kvm is usable)
    Run {
        /// VM name created by `vm create`
        #[arg(long)]
        name: String,
        /// Attach an installer ISO for this boot
        #[arg(long)]
        iso: Option<PathBuf>,
        /// Memory in MiB
        #[arg(long, default_value_t = 4096)]
        mem_mb: u32,
        /// vCPUs
        #[arg(long, default_value_t = 2)]
        cpus: u32,
        /// Display backend: gtk | sdl | none
        #[arg(long, default_value = "gtk")]
        display: String,
        /// Print the qemu-system-x86_64 command instead of running it
        #[arg(long)]
        dry_run: bool,
    },
    /// Show the Linux build/packaging tool inventory (qemu, flatpak, appimagetool, systemctl)
    Check,
}

#[derive(Debug, Subcommand)]
pub enum SkillCmd {
    /// List bundled skills
    List,
    /// Print a bundled SKILL.md to stdout
    Print {
        /// android | apple | windows | linux | all-hardware-release
        platform: String,
    },
    /// Copy bundled skills to the shared library (~/.agents/skills/engineering/platform-dev)
    Install {
        /// A single platform (default: all bundled skills)
        platform: Option<String>,
        /// Print what would be written without writing it
        #[arg(long)]
        dry_run: bool,
    },
}

/// Parse process arguments.
pub fn parse() -> Cli {
    Cli::parse()
}
