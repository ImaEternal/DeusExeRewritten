//! Follows the player pawn to its augmentations, skills and inventory.

use super::reader::*;
use super::*;

const VITAL_KEYS: [&str; 12] = [
    "Credits",
    "SkillPointsAvail",
    "SkillPointsTotal",
    "Energy",
    "EnergyMax",
    "Health",
    "HealthHead",
    "HealthTorso",
    "HealthLegLeft",
    "HealthLegRight",
    "HealthArmLeft",
    "HealthArmRight",
];

/// Longest object chain followed; the game's own lists are far shorter.
const CHAIN_LIMIT: usize = 128;

pub(super) fn object_ref(props: &[(String, Value)], key: &str) -> Option<i32> {
    props.iter().find_map(|(name, value)| match value {
        Value::Object(reference) if name.eq_ignore_ascii_case(key) && *reference > 0 => {
            Some(*reference)
        }
        _ => None,
    })
}

pub(super) fn int_prop(props: &[(String, Value)], key: &str) -> Option<i32> {
    props.iter().find_map(|(name, value)| match value {
        Value::Int(number) if name.eq_ignore_ascii_case(key) => Some(*number),
        _ => None,
    })
}

pub(super) fn flag_prop(props: &[(String, Value)], key: &str) -> bool {
    props
        .iter()
        .any(|(name, value)| name.eq_ignore_ascii_case(key) && matches!(value, Value::Bool(true)))
}

/// Class name and properties of the export an object reference points at.
pub(super) fn follow(package: &Package, reference: i32) -> Option<(String, Vec<(String, Value)>)> {
    let export = package
        .exports
        .get(usize::try_from(reference).ok()?.checked_sub(1)?)?;
    if export.size == 0 || export.offset.saturating_add(export.size) > package.data.len() {
        return None;
    }
    let props = read_properties(package, export)?;
    Some((package.class_name(export.class_index), props))
}

/// Walks a `first -> Next -> Next` list such as the augmentation, skill and
/// inventory chains, yielding each node once.
pub(super) fn walk(
    package: &Package,
    first: Option<i32>,
    link: &str,
) -> Vec<(String, Vec<(String, Value)>)> {
    let mut seen = Vec::new();
    let mut nodes = Vec::new();
    let mut next = first;
    while let Some(reference) = next {
        if nodes.len() >= CHAIN_LIMIT || seen.contains(&reference) {
            break;
        }
        seen.push(reference);
        let Some((class, props)) = follow(package, reference) else {
            break;
        };
        next = object_ref(&props, link);
        nodes.push((class, props));
    }
    nodes
}

pub(super) fn collect_player(package: &Package, props: &[(String, Value)], details: &mut Details) {
    for key in VITAL_KEYS {
        for (name, value) in props {
            if name.eq_ignore_ascii_case(key) {
                match value {
                    Value::Int(number) => details.vitals.push((key.to_owned(), *number as f32)),
                    Value::Float(number) => details.vitals.push((key.to_owned(), *number)),
                    _ => {}
                }
            }
        }
    }
    for (name, value) in props {
        if let Value::Float(number) = value
            && name.eq_ignore_ascii_case("CombatDifficulty")
        {
            details.difficulty = Some(*number);
        }
    }

    let manager = |key: &str| object_ref(props, key).and_then(|r| follow(package, r));

    if let Some((_, manager)) = manager("AugmentationSystem") {
        for (class, aug) in walk(package, object_ref(&manager, "FirstAug"), "Next") {
            details.augs.push(AugState {
                class,
                installed: flag_prop(&aug, "bHasIt"),
                active: flag_prop(&aug, "bIsActive"),
                level: (int_prop(&aug, "CurrentLevel").unwrap_or(0).clamp(0, 3) + 1) as u8,
            });
        }
    }
    if let Some((_, manager)) = manager("SkillSystem") {
        for (class, skill) in walk(package, object_ref(&manager, "FirstSkill"), "Next") {
            let level = int_prop(&skill, "CurrentLevel").unwrap_or(0).clamp(0, 3) as u8;
            details.skills.push((class, level));
        }
    }
    for (class, _) in walk(package, object_ref(props, "Inventory"), "Inventory") {
        if !class.eq_ignore_ascii_case("NanoKeyRing") {
            details.items.push(class);
        }
    }
}
