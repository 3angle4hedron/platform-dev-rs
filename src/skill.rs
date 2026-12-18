//! Bundled skills: the exact SKILL.md files shipped in `skills/<platform>/SKILL.md` are compiled
//! into the binary, so `platform-dev skill print <platform>` always matches the repo.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tools::{display_path, home_dir, CliError};

/// Skill file for one platform.
#[derive(Debug, Clone, Copy)]
pub struct BundledSkill {
    pub platform: &'static str,
    pub skill_name: &'static str,
    pub title: &'static str,
    pub body: &'static str,
}

const SKILLS: &[BundledSkill] = &[
    BundledSkill {
        platform: "android",
        skill_name: "platform-dev-android",
        title: "Android dev and emulation (AVD, adb, Gradle, NDK, scrcpy)",
        body: include_str!("../skills/android/SKILL.md"),
    },
    BundledSkill {
        platform: "apple",
        skill_name: "platform-dev-apple",
        title: "Apple dev (iOS/macOS: Xcode, simctl, SwiftUI, codesign)",
        body: include_str!("../skills/apple/SKILL.md"),
    },
    BundledSkill {
        platform: "windows",
        skill_name: "platform-dev-windows",
        title: "Windows dev (GNU cross-compile, Wine, QEMU VM, MSIX)",
        body: include_str!("../skills/windows/SKILL.md"),
    },
    BundledSkill {
        platform: "linux",
        skill_name: "platform-dev-linux",
        title: "Linux dev (native build, QEMU/KVM, Flatpak, AppImage, systemd)",
        body: include_str!("../skills/linux/SKILL.md"),
    },
    BundledSkill {
        platform: "all-hardware-release",
        skill_name: "platform-dev-all-hardware-release",
        title: "All-hardware release (CI matrix, free Apple runners, real-surface tests)",
        body: include_str!("../skills/all-hardware-release/SKILL.md"),
    },
];

/// Every bundled skill.
pub fn skills() -> &'static [BundledSkill] {
    SKILLS
}

/// Look up a bundled skill by platform name.
pub fn find(platform: &str) -> Option<&'static BundledSkill> {
    let key = platform.trim().to_ascii_lowercase();
    let key = match key.as_str() {
        "ios" | "macos" | "ios-macos" | "apple-ios-macos" | "ios/macos" => "apple",
        "all-hardware" | "release" | "all-hardware-release" | "all-hardware-release.md" => "all-hardware-release",
        other => other,
    };
    SKILLS.iter().find(|s| s.platform == key)
}

/// Platform names accepted by `skill print`.
pub fn platform_names() -> String {
    SKILLS.iter().map(|s| s.platform).collect::<Vec<_>>().join(", ")
}

/// List of (platform, skill_name, title) for machine output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillRow {
    pub platform: String,
    pub skill_name: String,
    pub title: String,
    pub bytes: usize,
}

/// Rows for `skill list --json`.
pub fn rows() -> Vec<SkillRow> {
    SKILLS
        .iter()
        .map(|s| SkillRow {
            platform: s.platform.to_string(),
            skill_name: s.skill_name.to_string(),
            title: s.title.to_string(),
            bytes: s.body.len(),
        })
        .collect()
}

/// `platform-dev skill list`
pub fn cmd_list(json: bool) -> Result<(), CliError> {
    if json {
        println!("{}", serde_json::to_string_pretty(&rows()).unwrap_or_default());
        return Ok(());
    }
    for s in SKILLS {
        println!("{:<22} {:<38} {} ({} bytes)", s.platform, s.skill_name, s.title, s.body.len());
    }
    Ok(())
}

/// Root directory `skill install` writes under: `$SKILLS_DIR` when set (install.sh uses the same
/// override), else `~/.agents/skills/engineering/platform-dev`.
pub fn install_root() -> PathBuf {
    match std::env::var_os("SKILLS_DIR") {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => home_dir().join(".agents/skills/engineering/platform-dev"),
    }
}

/// One installed skill row for `skill install --json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallRow {
    pub platform: String,
    pub skill_name: String,
    pub path: String,
    pub bytes: usize,
    pub status: String,
}

fn install_one(s: &BundledSkill, root: &Path, dry_run: bool) -> Result<InstallRow, CliError> {
    let dir = root.join(s.platform);
    let path = dir.join("SKILL.md");
    let existing = fs::read(&path).ok();
    let same = existing.as_deref() == Some(s.body.as_bytes());
    let status = if dry_run {
        if same {
            "unchanged"
        } else if existing.is_some() {
            "would-update"
        } else {
            "would-install"
        }
    } else if same {
        "unchanged"
    } else {
        fs::create_dir_all(&dir).map_err(|e| CliError::failed(format!("cannot create {}: {e}", dir.display())))?;
        fs::write(&path, s.body).map_err(|e| CliError::failed(format!("cannot write {}: {e}", path.display())))?;
        "installed"
    };
    Ok(InstallRow {
        platform: s.platform.to_string(),
        skill_name: s.skill_name.to_string(),
        path: display_path(&path),
        bytes: s.body.len(),
        status: status.to_string(),
    })
}

/// `platform-dev skill install [platform] [--dry-run]` — write the embedded SKILL.md files to the
/// shared skill library (`$SKILLS_DIR` or `~/.agents/skills/engineering/platform-dev/<name>/SKILL.md`).
pub fn cmd_install(platform: Option<&str>, dry_run: bool, json: bool) -> Result<(), CliError> {
    let root = install_root();
    let targets: Vec<&BundledSkill> =
        match platform {
            Some(p) => vec![find(p)
                .ok_or_else(|| CliError::usage(format!("unknown platform '{p}' (choose: {})", platform_names())))?],
            None => SKILLS.iter().collect(),
        };
    let mut rows = Vec::new();
    for s in targets {
        rows.push(install_one(s, &root, dry_run)?);
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&rows).unwrap_or_default());
        return Ok(());
    }
    for r in &rows {
        let verb = match r.status.as_str() {
            "installed" => "installed:",
            "unchanged" => "unchanged:",
            "would-install" => "would install:",
            _ => "would update:",
        };
        println!("{verb} {} ({})", r.path, r.skill_name);
    }
    Ok(())
}

/// `platform-dev skill print <platform>`
pub fn cmd_print(platform: &str) -> Result<(), CliError> {
    let Some(s) = find(platform) else {
        return Err(CliError::usage(format!("unknown platform '{platform}' (choose: {})", platform_names())));
    };
    print!("{}", s.body);
    if !s.body.ends_with('\n') {
        println!();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skill_has_frontmatter_and_points_at_cli() {
        for s in skills() {
            assert!(s.body.starts_with("---\n"), "{} missing frontmatter", s.platform);
            assert!(s.body.contains(&format!("name: {}", s.skill_name)), "{} name mismatch", s.platform);
            assert!(s.body.contains("platform-dev"), "{} does not mention the CLI", s.platform);
        }
    }

    #[test]
    fn apple_aliases_resolve() {
        for alias in ["apple", "ios", "macos", "iOS"] {
            let s = find(alias).unwrap();
            assert_eq!(s.platform, "apple");
        }
        assert!(find("plan9").is_none());
    }

    #[test]
    fn list_rows_match_platform_count() {
        assert_eq!(rows().len(), 5);
    }

    #[test]
    fn all_hardware_aliases_resolve() {
        for alias in ["all-hardware-release", "all-hardware", "release"] {
            let s = find(alias).unwrap();
            assert_eq!(s.platform, "all-hardware-release");
            assert_eq!(s.skill_name, "platform-dev-all-hardware-release");
        }
    }
}
