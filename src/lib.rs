//! platform-dev — develop, build and emulate apps on Android, Apple (iOS/macOS), Windows and Linux.
//!
//! One Rust binary (`platform-dev`) plus a bundled skill pack (`skills/<platform>/SKILL.md`).
//! Every external tool (adb, emulator, xcrun, rustup, wine, qemu) is called with fixed argv
//! through [`std::process::Command`]; this crate never builds shell strings to execute.
//!
//! Exit codes: `0` ok, `1` runtime failure, `2` usage error, `3` not supported on this host.

pub mod android;
pub mod apple;
pub mod cli;
pub mod doctor;
pub mod linux;
pub mod phone;
pub mod qmp;
pub mod skill;
pub mod tools;
pub mod vm;
pub mod windows;

use cli::{
    AndroidCmd, AppleCmd, AppleSimCmd, AppleVmCmd, Cli, Command, LinuxCmd, LinuxContainerCmd, LinuxVmCmd, PhoneCmd,
    SkillCmd, WindowsCmd, WindowsVmCmd,
};
use tools::CliError;

/// Crate version, printed by `platform-dev --version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Dispatch a parsed [`Cli`] to the platform module.
pub fn run(cli: Cli) -> Result<(), CliError> {
    let home = tools::home_dir();
    let sdk = android::Sdk::resolve(cli.sdk.as_deref(), &home);
    let json = cli.json;
    match cli.command {
        Command::Doctor => doctor::cmd_doctor(&sdk, json),
        Command::Targets => doctor::cmd_targets(&sdk, json),
        Command::Android { cmd } => match cmd {
            AndroidCmd::ListAvds => android::cmd_list_avds(&sdk, json),
            AndroidCmd::Devices => android::cmd_devices(&sdk, json),
            AndroidCmd::Boot { avd, headless, cold, port, wait, gpu, dry_run } => {
                android::cmd_boot(&sdk, &android::BootOpts { avd, headless, cold, port, wait_secs: wait, gpu, dry_run })
            }
            AndroidCmd::Install { apk, serial, no_reinstall } => {
                android::cmd_install(&sdk, &android::InstallOpts { apk, serial, reinstall: !no_reinstall })
            }
            AndroidCmd::Logcat { serial, lines, tag, follow, clear } => {
                android::cmd_logcat(&sdk, &android::LogcatOpts { serial, lines, tag, follow, clear })
            }
            AndroidCmd::Shot { out, serial } => android::cmd_shot(&sdk, &android::ShotOpts { out, serial }),
            AndroidCmd::Shell { serial, command } => android::cmd_shell(&sdk, &android::ShellOpts { serial, command }),
            AndroidCmd::NdkEnv { target, api } => android::cmd_ndk_env(&sdk, &target, api, json),
            AndroidCmd::Gradle { dir, task, release, dry_run } => {
                android::cmd_gradle(&android::GradleOpts { dir, task, release, dry_run })
            }
            AndroidCmd::Scrcpy { serial, extra, dry_run } => {
                android::cmd_scrcpy(&android::ScrcpyOpts { serial, extra, dry_run })
            }
        },
        Command::Apple { cmd } => match cmd {
            AppleCmd::Check => apple::cmd_check(json),
            AppleCmd::Scaffold { kind, name, out } => apple::cmd_scaffold(&kind, &name, &out),
            AppleCmd::Cross { dir, release, target, sdk, osxcross, dry_run } => {
                apple::cmd_cross(&apple::AppleCrossOpts { dir, release, target, sdk, osxcross, dry_run })
            }
            AppleCmd::Vm { cmd } => match cmd {
                AppleVmCmd::Create { name, image, opencore, ovmf_code, ovmf_vars, mem, cpus, disk, dir, dry_run } => {
                    apple::cmd_vm_create(&apple::AppleVmCreateOpts {
                        name,
                        image,
                        opencore,
                        ovmf_code,
                        ovmf_vars,
                        mem,
                        cpus,
                        disk,
                        dir,
                        dry_run,
                    })
                }
                AppleVmCmd::Run { name, install, headless, osk, opencore, vm_dir, dry_run } => {
                    apple::cmd_vm_run(&apple::AppleVmRunOpts {
                        name,
                        install,
                        headless,
                        osk,
                        opencore,
                        dir: vm_dir,
                        dry_run,
                    })
                }
                AppleVmCmd::List => apple::cmd_vm_list(json),
                AppleVmCmd::Stop { name, force, vm_dir } => apple::cmd_vm_stop(&name, force, vm_dir.as_deref()),
                AppleVmCmd::Screenshot { name, out, vm_dir } => {
                    apple::cmd_vm_screenshot(&name, &out, vm_dir.as_deref())
                }
            },
            AppleCmd::Sim { cmd } => match cmd {
                AppleSimCmd::List { available } => apple::cmd_sim_list(available, json),
                AppleSimCmd::Boot { udid, wait, open } => apple::cmd_sim_boot(&udid, wait, open),
                AppleSimCmd::Screenshot { out, udid } => apple::cmd_sim_screenshot(&out, udid.as_deref()),
                AppleSimCmd::Install { app, udid } => apple::cmd_sim_install(&app, udid.as_deref()),
                AppleSimCmd::Launch { bundle, udid } => apple::cmd_sim_launch(&bundle, udid.as_deref()),
                AppleSimCmd::Shutdown { udid } => apple::cmd_sim_shutdown(udid.as_deref()),
            },
        },
        Command::Windows { cmd } => match cmd {
            WindowsCmd::SetupGnu { install, dry_run } => windows::cmd_setup_gnu(install, dry_run, json),
            WindowsCmd::Cross { dir, release, dry_run } => windows::cmd_cross(dir.as_deref(), release, dry_run),
            WindowsCmd::RunWine { exe, args, dry_run } => windows::cmd_run_wine(&exe, &args, dry_run),
            WindowsCmd::Vm { cmd } => match cmd {
                WindowsVmCmd::Create {
                    name,
                    iso,
                    qcow2,
                    mem,
                    cpus,
                    disk,
                    display,
                    vnc_port,
                    disk_bus,
                    dir,
                    dry_run,
                } => windows::cmd_vm_create(&windows::VmCreateOpts {
                    name,
                    iso,
                    qcow2,
                    mem,
                    cpus,
                    disk,
                    display,
                    vnc_port,
                    disk_bus,
                    dir,
                    dry_run,
                }),
                WindowsVmCmd::Run { name, headless, port, guest_agent, vm_dir, dry_run } => {
                    windows::cmd_vm_run(&windows::VmRunOpts { name, headless, port, guest_agent, dir: vm_dir, dry_run })
                }
                WindowsVmCmd::List => windows::cmd_vm_list(json),
                WindowsVmCmd::Stop { name, force, vm_dir } => windows::cmd_vm_stop(&name, force, vm_dir.as_deref()),
                WindowsVmCmd::Screenshot { name, out, vm_dir } => {
                    windows::cmd_vm_screenshot(&name, &out, vm_dir.as_deref())
                }
                WindowsVmCmd::Share { name, dir, vm_dir } => windows::cmd_vm_share(&name, &dir, vm_dir.as_deref()),
                WindowsVmCmd::Exec { name, exe, args, timeout, vm_dir } => {
                    windows::cmd_vm_exec(&name, &exe, &args, timeout, vm_dir.as_deref())
                }
                WindowsVmCmd::SmokeTest { name, exe, args, timeout, vm_dir } => {
                    windows::cmd_vm_smoke_test(&name, &exe, &args, timeout, vm_dir.as_deref())
                }
            },
        },
        Command::Linux { cmd } => match cmd {
            LinuxCmd::Vm { cmd } => match cmd {
                LinuxVmCmd::List => linux::cmd_vm_list(json),
                LinuxVmCmd::Create { name, iso, disk_gb, mem_mb, cpus, dry_run } => {
                    linux::cmd_vm_create(&linux::CreateOpts { name, iso, disk_gb, mem_mb, cpus, dry_run })
                }
                LinuxVmCmd::Run { name, iso, mem_mb, cpus, display, dry_run } => {
                    linux::cmd_vm_run(&linux::RunOpts { name, iso, mem_mb, cpus, display, dry_run })
                }
                LinuxVmCmd::Check => linux::cmd_vm_check(json),
            },
            LinuxCmd::Container { cmd } => match cmd {
                LinuxContainerCmd::Run { image, name, detach, cmd, args } => {
                    let command = if !args.is_empty() {
                        args
                    } else if let Some(line) = cmd {
                        linux::split_command_line(&line)?
                    } else {
                        Vec::new()
                    };
                    linux::cmd_container_run(&linux::ContainerRunOpts { image, name, command, detach })
                }
                LinuxContainerCmd::List => linux::cmd_container_list(json),
                LinuxContainerCmd::Stop { name } => linux::cmd_container_stop(&name),
            },
        },
        Command::Phone { cmd } => match cmd {
            PhoneCmd::Devices => phone::cmd_devices(&sdk, json),
            PhoneCmd::Launch {
                app,
                serial,
                max_size,
                window_title,
                no_mirror,
                no_reverse,
                gateway_port,
                dry_run,
                extra,
            } => phone::cmd_launch(
                &sdk,
                &phone::LaunchOpts {
                    app,
                    serial,
                    max_size,
                    window_title,
                    no_mirror,
                    no_reverse,
                    gateway_port,
                    dry_run,
                    extra,
                },
            ),
            PhoneCmd::Mirror { serial, max_size, window_title, dry_run, extra } => {
                phone::cmd_mirror(&sdk, &phone::MirrorOpts { serial, max_size, window_title, dry_run, extra })
            }
            PhoneCmd::Reverse { port, serial, remove, list } => {
                phone::cmd_reverse(&sdk, &phone::ReverseOpts { port, serial, remove, list })
            }
            PhoneCmd::Screenshot { out, serial } => phone::cmd_screenshot(&sdk, &out, serial.as_deref()),
            PhoneCmd::Logcat { serial, lines, tag, follow, clear } => {
                phone::cmd_logcat(&sdk, &phone::PhoneLogcatOpts { serial, lines, tag, follow, clear })
            }
            PhoneCmd::WirelessPair { address, code, connect } => {
                phone::cmd_wireless_pair(&sdk, &address, &code, connect.as_deref())
            }
            PhoneCmd::InstallApk { apk, serial, no_reinstall } => {
                phone::cmd_install_apk(&sdk, &apk, serial.as_deref(), !no_reinstall)
            }
        },
        Command::Skill { cmd } => match cmd {
            SkillCmd::List => skill::cmd_list(json),
            SkillCmd::Print { platform } => skill::cmd_print(&platform),
            SkillCmd::Install { platform, dry_run } => skill::cmd_install(platform.as_deref(), dry_run, json),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn clap_parses_every_top_level_command() {
        for argv in [
            vec!["platform-dev", "doctor"],
            vec!["platform-dev", "targets"],
            vec!["platform-dev", "android", "list-avds"],
            vec!["platform-dev", "apple", "sim", "list"],
            vec!["platform-dev", "apple", "vm", "list"],
            vec!["platform-dev", "apple", "cross", "--dry-run"],
            vec!["platform-dev", "windows", "setup-gnu"],
            vec!["platform-dev", "windows", "vm", "list"],
            vec!["platform-dev", "windows", "vm", "create", "--name", "w", "--iso", "/x.iso"],
            vec!["platform-dev", "windows", "vm", "run", "--name", "w", "--headless", "--port", "3389"],
            vec!["platform-dev", "windows", "vm", "stop", "--name", "w", "--force"],
            vec!["platform-dev", "windows", "vm", "screenshot", "--name", "w", "--out", "/tmp/a.png"],
            vec!["platform-dev", "windows", "vm", "share", "--name", "w", "--dir", "/tmp"],
            vec!["platform-dev", "windows", "vm", "exec", "--name", "w", "--exe", "C:\\a.exe", "--", "-v"],
            vec!["platform-dev", "windows", "vm", "smoke-test", "--name", "w", "--exe", "C:\\a.exe"],
            vec!["platform-dev", "linux", "vm", "list"],
            vec!["platform-dev", "linux", "container", "run", "--image", "ubuntu:24.04", "--", "uname", "-a"],
            vec!["platform-dev", "linux", "container", "list"],
            vec!["platform-dev", "linux", "container", "stop", "--name", "c"],
            vec!["platform-dev", "phone", "devices"],
            vec!["platform-dev", "phone", "launch"],
            vec!["platform-dev", "phone", "launch", "--app", "ai.lobotomy.mobile", "--no-mirror"],
            vec!["platform-dev", "phone", "mirror", "--serial", "R5CY", "--max-size", "1024"],
            vec!["platform-dev", "phone", "reverse", "--port", "9120"],
            vec!["platform-dev", "phone", "screenshot", "--out", "/tmp/p.png"],
            vec!["platform-dev", "phone", "logcat", "--lines", "50", "--tag", "Lobotomy Labs"],
            vec![
                "platform-dev",
                "phone",
                "wireless-pair",
                "192.0.2.10:37123",
                "123456",
                "--connect",
                "192.0.2.10:5555",
            ],
            vec!["platform-dev", "phone", "install-apk", "/tmp/app.apk"],
            vec!["platform-dev", "skill", "print", "android"],
            vec!["platform-dev", "skill", "install"],
            vec!["platform-dev", "skill", "install", "all-hardware-release", "--dry-run"],
        ] {
            assert!(Cli::try_parse_from(&argv).is_ok(), "failed to parse {argv:?}");
        }
    }

    #[test]
    fn android_shell_accepts_hyphen_values() {
        let cli = Cli::try_parse_from(["platform-dev", "android", "shell", "getprop", "-x", "ro.build"]).unwrap();
        match cli.command {
            Command::Android { cmd: AndroidCmd::Shell { command, .. } } => {
                assert_eq!(command, vec!["getprop", "-x", "ro.build"]);
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }

    #[test]
    fn version_matches_cargo() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
    }
}
