//! Best-effort reader for the newest Deus Ex save.
//!
//! Save packages are Unreal binary packages, but the player name and common
//! stats are stored as text properties. This scans the printable strings and
//! reports the ones the launcher can show without the engine.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Clone, Debug, Default)]
pub struct SaveProfile {
    pub path: PathBuf,
    pub modified: u64,
    pub character: Option<String>,
    pub description: Option<String>,
    pub map_name: Option<String>,
    pub mesh: Option<String>,
    pub female: bool,
    pub details: crate::dxsave::Details,
}

/// One slot folder in the save directory, as the saves list shows it.
#[derive(Clone, Debug)]
pub struct Slot {
    pub dir: PathBuf,
    pub name: String,
    pub modified: u64,
    pub description: Option<String>,
    pub location: Option<String>,
}

/// Slot folders (`Save0001`, `Current`, ...) under `save_dir`, newest first.
/// Each is described from its small `SaveInfo.dxs` where there is one.
pub fn slots(save_dir: &Path) -> Vec<Slot> {
    let Ok(entries) = std::fs::read_dir(save_dir) else {
        return Vec::new();
    };
    let mut slots: Vec<Slot> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|entry| {
            let dir = entry.path();
            let mut files = Vec::new();
            collect_saves(&dir, &mut files);
            let modified = files.iter().map(|(m, _)| *m).max()?;
            let info = files.iter().find(|(_, p)| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("SaveInfo.dxs"))
            });
            let parsed = info
                .and_then(|(_, p)| std::fs::read(p).ok())
                .and_then(|bytes| crate::dxsave::parse(&bytes));
            Some(Slot {
                name: entry.file_name().to_string_lossy().into_owned(),
                description: parsed.as_ref().and_then(|p| p.description.clone()),
                location: parsed.and_then(|p| p.details.location),
                dir,
                modified,
            })
        })
        .collect();
    slots.sort_by_key(|s| std::cmp::Reverse(s.modified));
    slots
}

pub fn latest(save_dir: &Path) -> Option<SaveProfile> {
    let mut saves: Vec<(u64, PathBuf)> = Vec::new();
    collect_saves(save_dir, &mut saves);
    // One level of slot folders is common in mods.
    if let Ok(entries) = std::fs::read_dir(save_dir) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                collect_saves(&entry.path(), &mut saves);
            }
        }
    }
    saves.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    // Real package parsing first: combines the slot's level package with its
    // SaveInfo and reads PlayerPawn properties properly.
    let mut best: Option<(u64, PathBuf, crate::dxsave::ParsedSave)> = None;
    let mut description = None;
    let mut map_name = None;
    let mut info = crate::dxsave::Details::default();
    for (modified, path) in saves.iter().take(16) {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Some(parsed) = crate::dxsave::parse(&bytes) else {
            continue;
        };
        info.fill_missing(&parsed.details);
        if description.is_none() {
            description = parsed.description.clone();
        }
        if map_name.is_none() {
            map_name = parsed.map_name.clone();
        }
        let score = parsed.skins.len() + parsed.stats.len() + parsed.character.is_some() as usize;
        if score > 0
            && best
                .as_ref()
                .map(|(_, _, b)| score > b.skins.len() + b.stats.len())
                .unwrap_or(true)
        {
            best = Some((*modified, path.clone(), parsed));
        }
    }
    if let Some((modified, path, parsed)) = best {
        let character = parsed.character.clone().or_else(|| description.clone());
        let mut details = parsed.details;
        details.fill_missing(&info);
        return Some(SaveProfile {
            details,
            path,
            modified,
            character,
            description,
            map_name,
            mesh: parsed.mesh,
            female: parsed.female,
        });
    }
    if let Some(description) = description {
        let (modified, path) = saves.first()?.clone();
        return Some(SaveProfile {
            details: info,
            path,
            modified,
            character: Some(description),
            description: None,
            map_name: None,
            mesh: None,
            female: false,
        });
    }

    let (modified, path) = saves.into_iter().next()?;
    let bytes = std::fs::read(&path).ok()?;
    let mut character = None;
    let all_text: Vec<String> = printable_strings(&bytes);
    let female = all_text.iter().any(|text| {
        let lower = text.to_ascii_lowercase();
        lower.contains("female1")
            || lower.contains("bisfemale=true")
            || lower.contains("jcdentonfemale")
            || lower.contains("gfm_trench")
    });
    let mut skins: Vec<String> = Vec::new();
    for text in &all_text {
        for prefix in ["JCDentonTex", "Female1Tex", "FramesTex", "LensesTex"] {
            if let Some(position) = text.find(prefix) {
                let rest = &text[position..];
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                if name.len() > prefix.len() && !skins.iter().any(|s| s.eq_ignore_ascii_case(&name))
                {
                    skins.push(name);
                }
            }
        }
        for (key, value) in properties(text) {
            if key.eq_ignore_ascii_case("PlayerName")
                || key.eq_ignore_ascii_case("CharacterName")
                || key.eq_ignore_ascii_case("PawnName")
            {
                character.get_or_insert(value);
            }
        }
    }

    Some(SaveProfile {
        details: info,
        path,
        modified,
        character,
        description: None,
        map_name: None,
        mesh: None,
        female,
    })
}

const KEYS: [&str; 14] = [
    "PlayerName",
    "CharacterName",
    "PawnName",
    "Health",
    "Energy",
    "Credits",
    "SkillPointsAvailable",
    "SkillPoints",
    "Strength",
    "Agility",
    "Augmentations",
    "Description",
    "SaveName",
    "FriendlyName",
];

/// Finds `Key=value` pairs even when several properties are concatenated.
fn properties(text: &str) -> Vec<(String, String)> {
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    for key in KEYS {
        let needle = format!("{}=", key.to_ascii_lowercase());
        let mut start = 0;
        while let Some(offset) = lower[start..].find(&needle) {
            let position = start + offset;
            let value_start = position + needle.len();
            let value_end = next_key(&lower, value_start).unwrap_or(text.len());
            let value = text[value_start..value_end]
                .trim_matches(|c: char| c.is_control() || c == '\0' || c == ' ')
                .trim()
                .to_owned();
            if !value.is_empty() && value.len() <= 80 {
                found.push((key.to_owned(), value));
            }
            start = value_start;
        }
    }
    found
}

fn next_key(lower: &str, from: usize) -> Option<usize> {
    KEYS.iter()
        .filter_map(|key| {
            lower[from..]
                .find(&format!("{}=", key.to_ascii_lowercase()))
                .map(|offset| from + offset)
        })
        .min()
}

/// ASCII and UTF-16LE printable runs, longest first.
pub fn from_file(path: &Path) -> Option<SaveProfile> {
    let bytes = std::fs::read(path).ok()?;
    let modified = std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Some(parsed) = crate::dxsave::parse(&bytes) {
        let character = parsed.character.clone().or(parsed.description.clone());
        return Some(SaveProfile {
            details: parsed.details,
            path: path.to_path_buf(),
            modified,
            character,
            description: parsed.description,
            map_name: parsed.map_name,
            mesh: parsed.mesh,
            female: parsed.female,
        });
    }
    None
}

fn collect_saves(dir: &Path, saves: &mut Vec<(u64, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !is_save_file(&path) {
            continue;
        }
        let modified = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        saves.push((modified, path));
    }
}

fn is_save_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("dxs") || e.eq_ignore_ascii_case("sav"))
}

fn printable_strings(bytes: &[u8]) -> Vec<String> {
    let mut strings = Vec::new();

    let mut ascii = String::new();
    for &byte in bytes {
        if (0x20..0x7F).contains(&byte) {
            ascii.push(byte as char);
        } else {
            if ascii.len() >= 6 {
                strings.push(std::mem::take(&mut ascii));
            } else {
                ascii.clear();
            }
        }
    }
    if ascii.len() >= 6 {
        strings.push(ascii);
    }

    let mut index = 0;
    while index + 1 < bytes.len() {
        let mut text = String::new();
        while index + 1 < bytes.len()
            && bytes[index + 1] == 0
            && (0x20..0x7F).contains(&bytes[index])
        {
            text.push(bytes[index] as char);
            index += 2;
        }
        if text.len() >= 5 {
            strings.push(text);
        } else {
            index += 1;
        }
    }

    strings.sort_by_key(|s| std::cmp::Reverse(s.len()));
    strings.dedup();
    strings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_dxs_saves_and_subfolders() {
        let dir = std::env::temp_dir().join(format!("deusexe-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Slot1")).unwrap();
        let mut bytes = Vec::new();
        for ch in "PlayerName=Alex Denton".encode_utf16() {
            bytes.extend_from_slice(&ch.to_le_bytes());
        }
        std::fs::write(dir.join("Slot1/SaveInfo.dxs"), &bytes).unwrap();
        let found = latest(&dir).unwrap();
        assert_eq!(found.character.as_deref(), Some("Alex Denton"));
        assert!(is_save_file(Path::new("Save0000.dxs")));
        assert!(!is_save_file(Path::new("readme.txt")));
    }

    #[test]
    fn finds_utf16_and_ascii_properties() {
        let mut bytes = Vec::new();
        for ch in "PlayerName=Anna Navarre".encode_utf16() {
            bytes.extend_from_slice(&ch.to_le_bytes());
        }
        bytes.extend_from_slice(b"Health=100.000000");
        bytes.extend_from_slice(b"Credits=4200");
        let strings = printable_strings(&bytes);
        assert!(strings.iter().any(|s| s.contains("PlayerName=Anna")));
        assert!(strings.iter().any(|s| s.contains("Health=100")));
    }
}

#[cfg(test)]
mod real_save_tests {
    use super::*;

    /// Set `DEUSEXE_TEST_SAVE_DIR` to a folder holding real saves to run this.
    #[test]
    fn reads_augmentations_skills_and_info_from_a_real_save() {
        let Some(dir) = std::env::var_os("DEUSEXE_TEST_SAVE_DIR") else {
            return;
        };
        let profile = latest(Path::new(&dir)).expect("a readable save");
        let details = &profile.details;
        assert!(
            details
                .augs
                .iter()
                .any(|a| a.class == "AugIFF" && a.installed)
        );
        assert!(details.augs.len() >= 18, "{:?}", details.augs.len());
        assert!(details.skills.len() >= 11);
        assert!(details.saved_at.is_some());
        assert!(details.location.is_some());
        println!("{details:#?}");
    }
}
