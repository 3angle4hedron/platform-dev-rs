//! Bundled skills: the exact SKILL.md files shipped in `skills/<platform>/SKILL.md` are compiled
//! into the binary, so `platform-dev skill print <platform>` always matches the repo.

use serde::{Deserialize, Serialize};

use crate::tools::CliError;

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
        println!("{:<8} {:<22} {} ({} bytes)", s.platform, s.skill_name, s.title, s.body.len());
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
        assert_eq!(rows().len(), 4);
    }
}
