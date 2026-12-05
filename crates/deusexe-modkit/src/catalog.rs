//! Curated popular Deus Ex mods with their ModDB pages.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub page: &'static str,
    /// Set when the project publishes a stable, direct archive outside ModDB.
    pub direct_url: Option<&'static str>,
}

pub const MODS: &[ModEntry] = &[
    ModEntry {
        id: "gmdx",
        name: "GMDX",
        blurb: "Gameplay and AI overhaul with reworked levels, augmentations and stealth.",
        page: "https://www.moddb.com/mods/gmdx",
        direct_url: None,
    },
    ModEntry {
        id: "revision",
        name: "Deus Ex: Revision",
        blurb: "Redesigned environments, remastered soundtrack and rebalanced augmentations.",
        page: "https://www.moddb.com/mods/deus-ex-revision",
        direct_url: None,
    },
    ModEntry {
        id: "nameless",
        name: "The Nameless Mod",
        blurb: "A huge, fully voiced total conversion set inside a Deus Ex fan forum.",
        page: "https://www.moddb.com/mods/the-nameless-mod",
        direct_url: None,
    },
    ModEntry {
        id: "malkavian",
        name: "Malkavian Mod",
        blurb: "The legendary surreal comedy mod. Nothing is as it seems.",
        page: "https://www.moddb.com/mods/malkavian-mod",
        direct_url: None,
    },
    ModEntry {
        id: "zodiac",
        name: "Zodiac",
        blurb: "Full total conversion in a new setting with new weapons and story.",
        page: "https://www.moddb.com/mods/zodiac",
        direct_url: None,
    },
    ModEntry {
        id: "carone",
        name: "Hotel Carone",
        blurb: "A classic single-player mission pack with new levels and voice work.",
        page: "https://www.moddb.com/mods/hotel-carone",
        direct_url: None,
    },
    ModEntry {
        id: "transcended",
        name: "Deus Ex Transcended",
        blurb: "Mechanics and balance overhaul that keeps the original campaign.",
        page: "https://www.moddb.com/mods/deus-ex-transcended",
        direct_url: None,
    },
    ModEntry {
        id: "layd",
        name: "Lay D Denton Project",
        blurb: "Play the campaign as a female JC Denton, with new voice acting.",
        page: "https://www.moddb.com/mods/lay-d-denton-project",
        direct_url: None,
    },
    ModEntry {
        id: "2027",
        name: "2027",
        blurb: "Story-driven prequel total conversion set before Deus Ex.",
        page: "https://www.moddb.com/mods/2027",
        direct_url: None,
    },
    ModEntry {
        id: "nihilum",
        name: "Deus Ex: Nihilum",
        blurb: "Narrative-focused mod with new maps, characters and choices.",
        page: "https://www.moddb.com/mods/deus-ex-nihilum",
        direct_url: None,
    },
];

/// Filesystem-safe folder name for an automatic install.
pub fn folder_name(entry: &ModEntry) -> String {
    let cleaned: String = entry
        .name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { ' ' })
        .collect();
    let name = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() { entry.id.to_owned() } else { name }
}

pub fn by_id(id: &str) -> Option<&'static ModEntry> {
    MODS.iter().find(|m| m.id.eq_ignore_ascii_case(id))
}

/// Heuristic match between a catalog entry and an installed folder name.
pub fn installed_name(entry: &ModEntry, installed: &[String]) -> Option<String> {
    let needle = match entry.id {
        "layd" => "denton",
        "carone" => "carone",
        "nameless" => "nameless",
        _ => entry.id,
    };
    installed
        .iter()
        .find(|name| {
            let lower = name.to_lowercase();
            lower.contains(needle) || (entry.id == "revision" && lower.contains("revision"))
        })
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_ids_are_unique_and_look_up() {
        let mut ids: Vec<&str> = MODS.iter().map(|m| m.id).collect();
        ids.sort();
        let mut deduped = ids.clone();
        deduped.dedup();
        assert_eq!(ids, deduped);
        assert_eq!(by_id("GMDX").unwrap().name, "GMDX");
        assert!(by_id("nope").is_none());
    }

    #[test]
    fn folder_names_are_windows_safe() {
        assert_eq!(folder_name(by_id("revision").unwrap()), "Deus Ex Revision");
        assert_eq!(folder_name(by_id("gmdx").unwrap()), "GMDX");
    }

    #[test]
    fn matches_installed_folder_names() {
        let installed = vec!["GMDXv10".to_string(), "LayD_Denton".to_string()];
        assert_eq!(
            installed_name(by_id("gmdx").unwrap(), &installed).as_deref(),
            Some("GMDXv10")
        );
        assert_eq!(
            installed_name(by_id("layd").unwrap(), &installed).as_deref(),
            Some("LayD_Denton")
        );
        assert_eq!(installed_name(by_id("zodiac").unwrap(), &installed), None);
    }
}
