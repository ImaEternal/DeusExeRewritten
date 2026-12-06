//! Curated popular Deus Ex mods with their ModDB pages.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub page: &'static str,
    /// Curated ModDB file id of the primary release.
    pub download_id: Option<u32>,
    /// False for installers and sky-sized downloads that must be handled by hand.
    pub automatic: bool,
    pub note: &'static str,
}

pub const MODS: &[ModEntry] = &[
    ModEntry {
        id: "gmdx",
        name: "GMDX",
        blurb: "Gameplay and AI overhaul with reworked levels, augmentations and stealth.",
        page: "https://www.moddb.com/mods/gmdx",
        download_id: Some(124938),
        automatic: true,
        note: "2 GB NSIS installer",
    },
    ModEntry {
        id: "revision",
        name: "Deus Ex: Revision",
        blurb: "Redesigned environments, remastered soundtrack and rebalanced augmentations.",
        page: "https://www.moddb.com/mods/deus-ex-revision",
        download_id: Some(91726),
        automatic: true,
        note: "3.3 GB WIM content package",
    },
    ModEntry {
        id: "nameless",
        name: "The Nameless Mod",
        blurb: "A huge, fully voiced total conversion set inside a Deus Ex fan forum.",
        page: "https://www.moddb.com/mods/the-nameless-mod",
        download_id: Some(257283),
        automatic: true,
        note: "NSIS installer",
    },
    ModEntry {
        id: "malkavian",
        name: "Malkavian Mod",
        blurb: "The legendary surreal comedy mod. Nothing is as it seems.",
        page: "https://www.moddb.com/mods/malkavian-mod",
        download_id: Some(179060),
        automatic: true,
        note: "ZIP archive",
    },
    ModEntry {
        id: "zodiac",
        name: "Zodiac",
        blurb: "Full total conversion in a new setting with new weapons and story.",
        page: "https://www.moddb.com/mods/zodiac",
        download_id: Some(2710),
        automatic: true,
        note: "ZIP archive",
    },
    ModEntry {
        id: "carone",
        name: "Hotel Carone",
        blurb: "A classic single-player mission pack with new levels and voice work.",
        page: "https://www.moddb.com/mods/hotel-carone",
        download_id: Some(87693),
        automatic: true,
        note: "ZIP archive",
    },
    ModEntry {
        id: "transcended",
        name: "Deus Ex Transcended",
        blurb: "Mechanics and balance overhaul that keeps the original campaign.",
        page: "https://www.moddb.com/mods/deus-ex-transcended",
        download_id: Some(204279),
        automatic: true,
        note: "RAR archive",
    },
    ModEntry {
        id: "layd",
        name: "Lay D Denton Project",
        blurb: "Play the campaign as a female JC Denton, with new voice acting.",
        page: "https://www.moddb.com/mods/the-lay-d-denton-project",
        download_id: Some(224391),
        automatic: true,
        note: "ZIP archive",
    },
    ModEntry {
        id: "2027",
        name: "2027",
        blurb: "Story-driven prequel total conversion set before Deus Ex.",
        page: "https://www.moddb.com/mods/2027",
        download_id: Some(36637),
        automatic: true,
        note: "Inno Setup installer",
    },
    ModEntry {
        id: "redsun",
        name: "Redsun 2020",
        blurb: "Total conversion set in Japan with a new campaign and weapons.",
        page: "https://www.moddb.com/mods/redsun-2020",
        download_id: None,
        automatic: true,
        note: "RSS latest release",
    },
    ModEntry {
        id: "cassandra",
        name: "The Cassandra Project",
        blurb: "Classic spy-themed demo with realistic weapons and new levels.",
        page: "https://www.moddb.com/mods/the-cassandra-project",
        download_id: None,
        automatic: true,
        note: "RSS latest release",
    },
    ModEntry {
        id: "terminus",
        name: "Terminus Machina",
        blurb: "Hard post-apocalyptic total conversion with crafting and new skills.",
        page: "https://www.moddb.com/mods/terminus-machina",
        download_id: None,
        automatic: true,
        note: "RSS latest release",
    },
    ModEntry {
        id: "hatchet",
        name: "Hatchet",
        blurb: "Heavy-duty conversion mod with its own campaign.",
        page: "https://www.moddb.com/mods/hatchet",
        download_id: None,
        automatic: true,
        note: "RSS latest release",
    },
    ModEntry {
        id: "augmentique",
        name: "Augmentique",
        blurb: "Unlock and equip outfits for male and female JC.",
        page: "https://www.moddb.com/mods/augmentique",
        download_id: None,
        automatic: true,
        note: "RSS latest release",
    },
    ModEntry {
        id: "biomod",
        name: "BioMod",
        blurb: "Shifter-based gameplay overhaul with automatic augmentations.",
        page: "https://www.moddb.com/mods/biomod",
        download_id: None,
        automatic: true,
        note: "RSS latest release",
    },
    ModEntry {
        id: "nihilum",
        name: "Deus Ex: Nihilum",
        blurb: "Narrative-focused mod with new maps, characters and choices.",
        page: "https://www.moddb.com/mods/nihilum",
        download_id: Some(223958),
        automatic: true,
        note: "7z SFX + NSIS installer",
    },
];

/// Filesystem-safe folder name for an automatic install.
pub fn folder_name(entry: &ModEntry) -> String {
    let cleaned: String = entry
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                ' '
            }
        })
        .collect();
    let name = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        entry.id.to_owned()
    } else {
        name
    }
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
    fn automatic_entries_have_a_page() {
        for entry in MODS {
            if entry.automatic {
                assert!(
                    entry.page.starts_with("https://www.moddb.com/mods/"),
                    "{}",
                    entry.id
                );
            }
        }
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
