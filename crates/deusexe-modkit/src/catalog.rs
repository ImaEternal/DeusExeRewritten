//! Curated popular Deus Ex mods with their ModDB pages.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Multiplayer,
    TotalConversion,
    Campaign,
    Gameplay,
    GameFixes,
    Cosmetics,
}

impl Category {
    pub const ALL: [Category; 6] = [
        Category::Multiplayer,
        Category::TotalConversion,
        Category::Campaign,
        Category::Gameplay,
        Category::GameFixes,
        Category::Cosmetics,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Category::Multiplayer => "MULTIPLAYER AND DXMP",
            Category::TotalConversion => "TOTAL CONVERSIONS",
            Category::Campaign => "CAMPAIGN MODS",
            Category::Gameplay => "GAMEPLAY OVERHAULS",
            Category::GameFixes => "GAME FIXES",
            Category::Cosmetics => "COSMETICS",
        }
    }
}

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
    /// Steam app id when the mod is installed by Steam itself.
    pub steam_app: Option<u32>,
    /// For mods unpacked into the game folder: the content folder and the
    /// exe (relative to the game folder) that starts them.
    pub overlay: Option<(&'static str, &'static str)>,
    /// A pinned download outside ModDB: url, pin (sha256 or `content:` digest)
    /// and the folder inside the zip that holds the mod.
    pub direct: Option<(&'static str, &'static str, &'static str)>,
    pub note: &'static str,
    pub category: Category,
}

pub const MODS: &[ModEntry] = &[
    ModEntry {
        id: "dxmp-client",
        name: "DXMP Client",
        blurb: "Stand-alone multiplayer-only client with the community patch built in. Uses only the free demo and 1112fm patch files, so it runs beside your own copy without changing it.",
        page: "https://www.dropbox.com/scl/fo/b7kz5ihnfq626y78zeipx/APwqZOoccmX0V8ZfbLsCv94?rlkey=kbu78xd9h4j7n2cw0epj4uxwu&dl=0",
        download_id: None,
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: Some((
            "https://www.dropbox.com/scl/fo/b7kz5ihnfq626y78zeipx/APwqZOoccmX0V8ZfbLsCv94?rlkey=kbu78xd9h4j7n2cw0epj4uxwu&dl=1",
            "content:88320a8899d5653db0f39287b43e4657991b91ea81d0c65f9f963954e5a6b5d4",
            "Deus Ex",
        )),
        note: "236 MB · own folder, removable · checked against a pinned digest",
        category: Category::Multiplayer,
    },
    ModEntry {
        id: "dxmp-patch-info",
        name: "DXMP Multiplayer Patch",
        blurb: "Community patches and multiplayer settings for your own copy. Install it from the Patches tab, where it can be removed again.",
        page: "https://www.dropbox.com/scl/fo/qel2vc00eqiewno8rk52v/AG5dCv13t9D43IPH8muwehs?rlkey=c2gmqx32c8scj8moyb597p0av&dl=0",
        download_id: None,
        automatic: false,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "installs from the Patches tab",
        category: Category::Multiplayer,
    },
    ModEntry {
        id: "hx-coop",
        name: "HX Co-op",
        blurb: "Co-op client by Han. Follow its installation guide, ideally on a fresh copy of the game.",
        page: "https://wiki.deusexcoop.com/index.php?title=Installation",
        download_id: None,
        automatic: false,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "install by hand",
        category: Category::Multiplayer,
    },
    ModEntry {
        id: "masterserver",
        name: "Masterserver patch and guide",
        blurb: "How to join Deus Ex multiplayer now that GameSpy is closed.",
        page: "https://deusexhq.github.io/#dxms/",
        download_id: None,
        automatic: false,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "guide",
        category: Category::Multiplayer,
    },
    ModEntry {
        id: "dxmp-mods",
        name: "DXMP mod collection",
        blurb: "Multiplayer mods and addons collected on ModDB.",
        page: "https://www.moddb.com/games/deus-ex/addons/deusex-mods",
        download_id: None,
        automatic: false,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "browse and install by hand",
        category: Category::Multiplayer,
    },
    ModEntry {
        id: "gmdx",
        name: "GMDX",
        blurb: "Gameplay and AI overhaul with reworked levels, augmentations and stealth.",
        page: "https://www.moddb.com/mods/gmdx",
        download_id: Some(124938),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "2 GB NSIS installer",
        category: Category::Gameplay,
    },
    ModEntry {
        id: "revision",
        name: "Deus Ex: Revision",
        blurb: "Redesigned environments, remastered soundtrack and rebalanced augmentations.",
        page: "https://www.moddb.com/mods/deus-ex-revision",
        download_id: Some(91726),
        automatic: false,
        steam_app: Some(397550),
        overlay: None,
        direct: None,
        note: "Free on Steam; needs Deus Ex GOTY in the same Steam library. Installed and updated by Steam.",
        category: Category::TotalConversion,
    },
    ModEntry {
        id: "nameless",
        name: "The Nameless Mod",
        blurb: "A huge, fully voiced total conversion set inside a Deus Ex fan forum.",
        page: "https://www.moddb.com/mods/the-nameless-mod",
        download_id: Some(298128),
        automatic: true,
        steam_app: None,
        overlay: Some(("TNM2", "System/TNM.exe")),
        direct: None,
        note: "1.22 GB installer · 2.0 content update",
        category: Category::TotalConversion,
    },
    ModEntry {
        id: "malkavian",
        name: "Malkavian Mod",
        blurb: "The legendary surreal comedy mod. Nothing is as it seems.",
        page: "https://www.moddb.com/mods/malkavian-mod",
        download_id: Some(179060),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "19 MB ZIP · beta",
        category: Category::TotalConversion,
    },
    ModEntry {
        id: "zodiac",
        name: "Zodiac",
        blurb: "Full total conversion in a new setting with new weapons and story.",
        page: "https://www.moddb.com/mods/zodiac",
        download_id: Some(2710),
        automatic: false,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "62 MB ZIP · old NSIS installer, install by hand",
        category: Category::TotalConversion,
    },
    ModEntry {
        id: "carone",
        name: "Hotel Carone",
        blurb: "A classic single-player mission pack with new levels and voice work.",
        page: "https://www.moddb.com/mods/hotel-carone",
        download_id: Some(87693),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "28 MB ZIP",
        category: Category::Campaign,
    },
    ModEntry {
        id: "transcended",
        name: "Deus Ex Transcended",
        blurb: "Mechanics and balance overhaul that keeps the original campaign.",
        page: "https://www.moddb.com/mods/deus-ex-transcended",
        download_id: Some(298005),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "RAR archive",
        category: Category::Gameplay,
    },
    ModEntry {
        id: "layd",
        name: "Lay D Denton Project",
        blurb: "Play the campaign as a female JC Denton, with new voice acting.",
        page: "https://www.moddb.com/mods/the-lay-d-denton-project",
        download_id: Some(224391),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "ZIP archive",
        category: Category::Campaign,
    },
    ModEntry {
        id: "2027",
        name: "2027",
        blurb: "Story-driven prequel total conversion set before Deus Ex.",
        page: "https://www.moddb.com/mods/2027",
        download_id: Some(36637),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "291 MB installer",
        category: Category::TotalConversion,
    },
    ModEntry {
        id: "redsun",
        name: "Redsun 2020",
        blurb: "Total conversion set in Japan with a new campaign and weapons.",
        page: "https://www.moddb.com/mods/redsun-2020",
        download_id: Some(265481),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "168 MB setup · 4.1",
        category: Category::TotalConversion,
    },
    ModEntry {
        id: "cassandra",
        name: "The Cassandra Project",
        blurb: "Classic spy-themed demo with realistic weapons and new levels.",
        page: "https://www.moddb.com/mods/the-cassandra-project",
        download_id: Some(15449),
        automatic: false,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "24 MB installer · demo · old NSIS installer, install by hand",
        category: Category::Campaign,
    },
    ModEntry {
        id: "terminus",
        name: "Terminus Machina",
        blurb: "Hard post-apocalyptic total conversion with crafting and new skills.",
        page: "https://www.moddb.com/mods/terminus-machina",
        download_id: Some(95090),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "331 MB ZIP · 2.0",
        category: Category::TotalConversion,
    },
    ModEntry {
        id: "augmentique",
        name: "Augmentique",
        blurb: "Unlock and equip 80+ outfits for male and female JC.",
        page: "https://www.moddb.com/mods/augmentique",
        download_id: Some(291517),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "RSS latest release",
        category: Category::Cosmetics,
    },
    ModEntry {
        id: "biomod",
        name: "BioMod",
        blurb: "Shifter-based overhaul with pickpocketing, ledge grab and autosave.",
        page: "https://www.moddb.com/mods/biomod",
        download_id: Some(87014),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "RSS latest release",
        category: Category::Gameplay,
    },
    ModEntry {
        id: "nihilum",
        name: "Deus Ex: Nihilum",
        blurb: "Narrative-focused mod with new maps, characters and choices.",
        page: "https://www.moddb.com/mods/nihilum",
        download_id: Some(55100),
        automatic: false,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "1 GB installer with its own steps, install by hand",
        category: Category::Campaign,
    },
    ModEntry {
        id: "community-update",
        name: "Deus Ex Community Update",
        blurb: "Community bugfix and modernization package: engine fixes, patch 1.112fm, translations and optional submods.",
        page: "https://www.moddb.com/mods/deus-ex-community-update",
        download_id: Some(247485),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "1.4 GB installer",
        category: Category::GameFixes,
    },
    ModEntry {
        id: "lipsync",
        name: "JC Lip Sync Fix",
        blurb: "Repairs broken NPC facial lip-sync during conversations.",
        page: "https://www.moddb.com/mods/joe-wintergreens-deus-ex-lipsync-mod",
        download_id: Some(219069),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "1.5 MB ZIP",
        category: Category::GameFixes,
    },
    ModEntry {
        id: "new-vision",
        name: "New Vision",
        blurb: "High-resolution world, character and item texture restoration.",
        page: "https://www.moddb.com/mods/new-vision",
        download_id: Some(236176),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "1 GB RAR · DXT 1.0",
        category: Category::Cosmetics,
    },
    ModEntry {
        id: "hdtp",
        name: "Project HDTP",
        blurb: "High-definition character, weapon and prop models with textures.",
        page: "https://www.moddb.com/mods/project-hdtp",
        download_id: Some(92337),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "220 MB installer · beta 3",
        category: Category::Cosmetics,
    },
    ModEntry {
        id: "shifter",
        name: "Shifter",
        blurb: "Vanilla-plus overhaul: alt-fires, new augmentations, restored content and bugfixes.",
        page: "https://www.moddb.com/mods/shifter1",
        download_id: Some(58222),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "1.8 MB ZIP",
        category: Category::Gameplay,
    },
    ModEntry {
        id: "vmd",
        name: "Vanilla? Madder. (VMD)",
        blurb: "Vanilla-plus RPG overhaul: skill trees, hunger and stress, QOL; layers under other mods.",
        page: "https://www.moddb.com/mods/vanilla-madder",
        download_id: Some(309387),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "2.3 GB ZIP · phase 2.0O",
        category: Category::Gameplay,
    },
    ModEntry {
        id: "palimpsest",
        name: "Palimpsest",
        blurb: "Liminal-space exploration mod with an eerie campaign and almost no combat.",
        page: "https://www.moddb.com/mods/palimpsest",
        download_id: Some(319669),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "185 MB installer · 1.0.4",
        category: Category::Campaign,
    },
    ModEntry {
        id: "machine-god",
        name: "Deus Ex: Machine God",
        blurb: "Large new campaign total conversion, currently in public testing.",
        page: "https://www.moddb.com/mods/deus-ex-machine-god",
        download_id: Some(313570),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "486 MB ZIP · build 0.8.3 test",
        category: Category::TotalConversion,
    },
    ModEntry {
        id: "engalus",
        name: "Engalus",
        blurb: "Full fan campaign total conversion released after years of development.",
        page: "https://www.moddb.com/mods/engalus",
        download_id: Some(282995),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "66 MB ZIP",
        category: Category::TotalConversion,
    },
    ModEntry {
        id: "burden",
        name: "Burden of 80 Proof",
        blurb: "Cult oddball campaign with new maps, jokes and custom content.",
        page: "https://www.moddb.com/mods/burden-of-80-proof",
        download_id: Some(7100),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "41 MB installer · 2.0",
        category: Category::TotalConversion,
    },
    ModEntry {
        id: "der-zeit-mann",
        name: "Der Zeit Mann",
        blurb: "German time-travel campaign mod, small and complete.",
        page: "https://www.moddb.com/mods/der-zeit-mann",
        download_id: Some(20133),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "7.7 MB installer",
        category: Category::Campaign,
    },
    ModEntry {
        id: "second-revision",
        name: "Second Revision",
        blurb: "DX12 renderer with FSR/DLSS/XeSS, ray tracing and dynamic shadows.",
        page: "https://www.moddb.com/mods/second-revision",
        download_id: Some(321587),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "225 MB ZIP · 0.3.0",
        category: Category::GameFixes,
    },
    ModEntry {
        id: "purist",
        name: "The Purist Mod",
        blurb: "Bug and visual fixes that keep the original vanilla style.",
        page: "https://www.moddb.com/mods/the-purist-mod",
        download_id: Some(313580),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "67 MB ZIP · 1.3",
        category: Category::GameFixes,
    },
    ModEntry {
        id: "gmdx-ae",
        name: "GMDX: Augmented Edition",
        blurb: "Actively maintained GMDX fork with rebalanced AI, augmentations and DXVK fixes.",
        page: "https://www.moddb.com/mods/give-me-deus-ex-augmented-edition",
        download_id: Some(308769),
        automatic: false,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "1.2 full release + hotfix · custom installer, install by hand",
        category: Category::Gameplay,
    },
    ModEntry {
        id: "randomizer",
        name: "Deus Ex Randomizer",
        blurb: "Shuffles items, weapons, augmentations, doors and maps every run.",
        page: "https://www.moddb.com/mods/deus-ex-randomizer",
        download_id: Some(309075),
        automatic: false,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "75 MB installer · 3.7.1 · runs its own installer, install by hand",
        category: Category::Gameplay,
    },
    ModEntry {
        id: "helios",
        name: "Helios Texture Overhaul",
        blurb: "All-in-one high-resolution texture overhaul package.",
        page: "https://www.moddb.com/mods/helios-texture-overhaul",
        download_id: Some(216800),
        automatic: false,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "2.3 GB 7z · HTO 2.0 · custom installer, install by hand",
        category: Category::Cosmetics,
    },
    ModEntry {
        id: "gore",
        name: "Deus Ex Gore Mod",
        blurb: "Adds dismemberment and blood effects.",
        page: "https://www.moddb.com/mods/deus-ex-gore-mod",
        download_id: Some(47748),
        automatic: true,
        steam_app: None,
        overlay: None,
        direct: None,
        note: "1.3 MB RAR · 2.0",
        category: Category::Cosmetics,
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
    let folder = folder_name(entry).to_lowercase();
    if let Some(exact) = installed.iter().find(|n| n.to_lowercase() == folder) {
        return Some(exact.clone());
    }
    let needle = match entry.id {
        "layd" => "denton",
        "carone" => "carone",
        "nameless" => "tnm2",
        "vmd" => "vanilla",
        "community-update" => "community",
        "lipsync" => "lipsync",
        "new-vision" => "vision",
        "hdtp" => "hdtp",
        "machine-god" => "machine",
        "der-zeit-mann" => "zeit",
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
                    entry.page.starts_with("https://www.moddb.com/mods/")
                        || (entry.direct.is_some() && entry.page.starts_with("https://")),
                    "{}",
                    entry.id
                );
                if let Some((url, pin, _)) = entry.direct {
                    assert!(url.starts_with("https://"));
                    assert_eq!(pin.trim_start_matches("content:").len(), 64);
                }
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

#[cfg(test)]
mod category_tests {
    use super::*;

    #[test]
    fn every_category_has_an_entry() {
        for category in Category::ALL {
            assert!(
                MODS.iter().any(|entry| entry.category == category),
                "{category:?} has no mods"
            );
        }
    }

    #[test]
    fn ids_are_unique() {
        for (index, entry) in MODS.iter().enumerate() {
            assert!(
                !MODS[index + 1..].iter().any(|other| other.id == entry.id),
                "duplicate id {}",
                entry.id
            );
        }
    }
}
