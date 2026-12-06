//! Minimal Unreal Engine 1 package reader for Deus Ex `.dxs` saves.
//!
//! Reads the version-68 header, name/import/export tables and tagged properties.
//! That is enough to read `DeusExSaveInfo` and the saved PlayerPawn's
//! `MultiSkins`, mesh and stats.

/// One augmentation as the save stored it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AugState {
    /// Unreal class, e.g. `AugCloak`.
    pub class: String,
    pub installed: bool,
    pub active: bool,
    /// 1 to 4 once installed.
    pub level: u8,
}

/// Everything beyond the basic identity: what the Profile tab shows.
#[derive(Debug, Default, Clone)]
pub struct Details {
    pub augs: Vec<AugState>,
    /// Skill class and level (0 untrained .. 3 master).
    pub skills: Vec<(String, u8)>,
    /// Numeric player properties that differ from the class defaults.
    pub vitals: Vec<(String, f32)>,
    /// Inventory item classes, in pickup order.
    pub items: Vec<String>,
    pub difficulty: Option<f32>,
    /// Year, month, day, hour, minute, second.
    pub saved_at: Option<[i32; 6]>,
    pub location: Option<String>,
    pub save_count: Option<i32>,
}

impl Details {
    /// Keeps what is set here and takes the rest from `other`; the slot's
    /// SaveInfo and its level package each know different things.
    pub fn fill_missing(&mut self, other: &Details) {
        if self.augs.is_empty() {
            self.augs = other.augs.clone();
        }
        if self.skills.is_empty() {
            self.skills = other.skills.clone();
        }
        if self.vitals.is_empty() {
            self.vitals = other.vitals.clone();
        }
        if self.items.is_empty() {
            self.items = other.items.clone();
        }
        self.difficulty = self.difficulty.or(other.difficulty);
        self.saved_at = self.saved_at.or(other.saved_at);
        if self.location.is_none() {
            self.location = other.location.clone();
        }
        self.save_count = self.save_count.or(other.save_count);
    }
}

#[derive(Debug, Default, Clone)]
pub struct ParsedSave {
    pub details: Details,
    pub description: Option<String>,
    pub map_name: Option<String>,
    pub character: Option<String>,
    pub mesh: Option<String>,
    pub skins: Vec<String>,
    pub stats: Vec<(String, String)>,
    pub female: bool,
}

#[cfg(test)]
mod fixture;
mod parse;
mod player;
mod reader;

pub use parse::parse;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_index_round_trips() {
        let mut reader = Reader::new(&[0x4b, 0x03], 0);
        assert_eq!(reader.compact_index(), Some(203));
        let mut reader = Reader::new(&[0x85], 0);
        assert_eq!(reader.compact_index(), Some(-5));
    }

    #[test]
    fn rejects_non_package_data() {
        assert!(parse(b"not a package").is_none());
    }

    use super::fixture::{Obj, Prop, package};
    use super::reader::Reader;

    fn sample() -> Vec<u8> {
        package(&[
            Obj {
                class: "DeusExSaveInfo",
                name: "SaveInfo0",
                props: vec![
                    Prop::Str("Description", "Hell's Kitchen"),
                    Prop::Str("MissionLocation", "NYC"),
                    Prop::Int("Year", 2026),
                    Prop::Int("Month", 12),
                    Prop::Int("Day", 6),
                ],
            },
            Obj {
                class: "JCDentonMale",
                name: "JCDentonMale0",
                props: vec![
                    Prop::Obj("AugmentationSystem", 3),
                    Prop::Obj("SkillSystem", 5),
                    Prop::Int("Credits", 1234),
                ],
            },
            Obj {
                class: "AugmentationManager",
                name: "AugmentationManager0",
                props: vec![Prop::Obj("FirstAug", 4)],
            },
            Obj {
                class: "AugCloak",
                name: "AugCloak0",
                props: vec![
                    Prop::Bool("bHasIt"),
                    Prop::Bool("bIsActive"),
                    Prop::Int("CurrentLevel", 2),
                    Prop::Obj("Next", 6),
                ],
            },
            Obj {
                class: "SkillManager",
                name: "SkillManager0",
                props: vec![Prop::Obj("FirstSkill", 7)],
            },
            Obj {
                class: "AugIFF",
                name: "AugIFF0",
                props: vec![Prop::Bool("bHasIt")],
            },
            Obj {
                class: "SkillWeaponPistol",
                name: "SkillWeaponPistol0",
                props: vec![Prop::Int("CurrentLevel", 2)],
            },
        ])
    }

    #[test]
    fn reads_augmentations_skills_and_info_from_a_synthetic_save() {
        let save = parse(&sample()).expect("parses");
        let d = &save.details;
        assert_eq!(save.description.as_deref(), Some("Hell's Kitchen"));
        assert_eq!(d.location.as_deref(), Some("NYC"));
        assert_eq!(d.saved_at.map(|t| [t[0], t[1], t[2]]), Some([2026, 12, 6]));
        assert_eq!(d.vitals, vec![("Credits".to_owned(), 1234.0)]);
        assert_eq!(d.augs.len(), 2);
        assert_eq!(
            (
                d.augs[0].class.as_str(),
                d.augs[0].installed,
                d.augs[0].active,
                d.augs[0].level
            ),
            ("AugCloak", true, true, 3)
        );
        assert!(d.augs[1].installed && !d.augs[1].active);
        assert_eq!(d.skills, vec![("SkillWeaponPistol".to_owned(), 2)]);
    }

    #[test]
    fn a_cyclic_aug_chain_terminates() {
        let bytes = package(&[
            Obj {
                class: "JCDentonMale",
                name: "P",
                props: vec![Prop::Obj("AugmentationSystem", 2)],
            },
            Obj {
                class: "AugmentationManager",
                name: "M",
                props: vec![Prop::Obj("FirstAug", 3)],
            },
            Obj {
                class: "AugIFF",
                name: "A",
                props: vec![Prop::Bool("bHasIt"), Prop::Obj("Next", 3)],
            },
        ]);
        assert_eq!(parse(&bytes).unwrap().details.augs.len(), 1);
    }

    #[test]
    fn truncated_or_corrupted_packages_never_panic() {
        let bytes = sample();
        for cut in 0..bytes.len() {
            let _ = parse(&bytes[..cut]);
        }
        for at in 0..bytes.len() {
            let mut damaged = bytes.clone();
            damaged[at] ^= 0xff;
            let _ = parse(&damaged);
        }
    }
}
