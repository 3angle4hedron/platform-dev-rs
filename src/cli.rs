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
}

#[derive(Debug, Subcommand)]
pub enum LinuxCmd {
    /// QEMU/KVM virtual machine helper
    Vm {
        #[command(subcommand)]
        cmd: LinuxVmCmd,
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
        /// android | apple | windows | linux
        platform: String,
    },
}

/// Parse process arguments.
pub fn parse() -> Cli {
    Cli::parse()
}
