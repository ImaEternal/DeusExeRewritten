//! Package header, tables and the `parse` entry point.

use super::player::collect_player;
use super::reader::*;
use super::*;

const STAT_KEYS: [&str; 10] = [
    "health",
    "energy",
    "credits",
    "skillpoints",
    "strength",
    "agility",
    "augmentation",
    "accuracy",
    "speed",
    "swimming",
];

pub fn parse(bytes: &[u8]) -> Option<ParsedSave> {
    let mut reader = Reader::new(bytes, 0);
    if reader.u32()? != 0x9E2A83C1 {
        return None;
    }
    let _version = reader.u32()?;
    let _flags = reader.u32()?;
    let name_count = reader.u32()? as usize;
    let name_offset = reader.u32()? as usize;
    let export_count = reader.u32()? as usize;
    let export_offset = reader.u32()? as usize;
    let import_count = reader.u32()? as usize;
    let import_offset = reader.u32()? as usize;
    // Every table entry takes at least one byte, so a count beyond the file
    // size is corrupt; this also bounds the preallocations below.
    if name_count > bytes.len() || export_count > bytes.len() || import_count > bytes.len() {
        return None;
    }

    let mut reader = Reader::new(bytes, name_offset);
    let mut names = Vec::with_capacity(name_count);
    for _ in 0..name_count {
        names.push(reader.fstring()?);
        reader.u32()?;
    }

    let mut reader = Reader::new(bytes, import_offset);
    let mut imports = Vec::with_capacity(import_count);
    for _ in 0..import_count {
        let _class_package = reader.compact_index()?;
        let _class_name = reader.compact_index()?;
        let _package_index = reader.i32()?;
        let object = reader.compact_index()?;
        imports.push(Import {
            object: names
                .get(object.max(0) as usize)
                .cloned()
                .unwrap_or_default(),
        });
    }

    let mut reader = Reader::new(bytes, export_offset);
    let mut exports = Vec::with_capacity(export_count);
    for _ in 0..export_count {
        let class_index = reader.compact_index()?;
        let _super = reader.compact_index()?;
        let _package = reader.i32()?;
        let name = reader.compact_index()?;
        let flags = reader.u32()?;
        let size = reader.compact_index()?.max(0) as usize;
        let offset = if size > 0 {
            reader.compact_index()?.max(0) as usize
        } else {
            0
        };
        exports.push(Export {
            class_index,
            name: names.get(name.max(0) as usize).cloned().unwrap_or_default(),
            flags,
            size,
            offset,
        });
    }

    let package = Package {
        names,
        imports,
        exports,
        data: bytes,
    };

    let mut save = ParsedSave::default();
    let mut found_player = false;
    let mut player_seen = false;
    let mut player_name = None;
    for export in &package.exports {
        if export.size == 0 || export.offset.saturating_add(export.size) > bytes.len() {
            continue;
        }
        let class = package.class_name(export.class_index).to_ascii_lowercase();
        let is_save_info = class.contains("saveinfo");
        let is_replication = class.contains("playerreplicationinfo");
        let is_player = class.contains("playerpawn")
            || class.contains("deusexplayer")
            || class.contains("jcdenton");
        if !is_save_info && !is_player && !is_replication {
            continue;
        }
        let Some(props) = read_properties(&package, export) else {
            continue;
        };
        if is_save_info {
            for (name, value) in &props {
                if let Value::Str(text) = value {
                    let key = name.to_ascii_lowercase();
                    if key == "description" || key == "savename" {
                        save.description.get_or_insert_with(|| text.clone());
                    } else if key == "mapname" {
                        save.map_name.get_or_insert_with(|| text.clone());
                    } else if key == "missionlocation" {
                        save.details.location.get_or_insert_with(|| text.clone());
                    }
                }
            }
            let int = |key: &str| {
                props.iter().find_map(|(name, value)| match value {
                    Value::Int(number) if name.eq_ignore_ascii_case(key) => Some(*number),
                    _ => None,
                })
            };
            if let (Some(y), Some(mo), Some(d)) = (int("Year"), int("Month"), int("Day")) {
                save.details.saved_at.get_or_insert([
                    y,
                    mo,
                    d,
                    int("Hour").unwrap_or(0),
                    int("Minute").unwrap_or(0),
                    int("Second").unwrap_or(0),
                ]);
            }
            if let Some(count) = int("saveCount") {
                save.details.save_count.get_or_insert(count);
            }
        }
        if is_replication {
            for (name, value) in &props {
                if name.eq_ignore_ascii_case("PlayerName")
                    && let Value::Str(text) = value
                    && !text.is_empty()
                {
                    player_name = Some(text.clone());
                }
            }
        }
        if is_player {
            found_player = true;
            if !player_seen {
                player_seen = true;
                collect_player(&package, &props, &mut save.details);
            }
            for (name, value) in props {
                let key = name.to_ascii_lowercase();
                match value {
                    Value::Object(reference) => {
                        let object = package.object_name(reference);
                        if key == "mesh" {
                            save.mesh = Some(object.clone());
                        }
                        if key == "multiskins"
                            && (object.contains("Tex")
                                || object.contains("Frames")
                                || object.contains("Lenses"))
                            && !save.skins.iter().any(|s| s.eq_ignore_ascii_case(&object))
                        {
                            save.skins.push(object);
                        }
                    }
                    Value::Str(text) => {
                        if key == "playername" || key == "name" || key == "friendlyname" {
                            save.character.get_or_insert(text.clone());
                        } else if key == "selectionmesh" && save.mesh.is_none() {
                            save.mesh = Some(text.clone());
                        }
                    }
                    Value::Int(number) => {
                        if STAT_KEYS.iter().any(|k| key.contains(k)) {
                            save.stats.push((name, number.to_string()));
                        }
                    }
                    Value::Float(number) => {
                        if STAT_KEYS.iter().any(|k| key.contains(k)) {
                            save.stats.push((name, format!("{number:.0}")));
                        }
                    }
                    Value::Bool(flag) => {
                        if key.contains("female") && flag {
                            save.female = true;
                        }
                    }
                    Value::Other => {}
                }
            }
        }
    }
    if save.character.is_none() {
        save.character = player_name;
    }
    if !found_player && save.description.is_none() && save.character.is_none() {
        return None;
    }
    if save.female
        || save
            .skins
            .iter()
            .any(|s| s.to_ascii_lowercase().contains("female") || s.starts_with("Female1"))
        || save
            .mesh
            .as_deref()
            .is_some_and(|m| m.to_ascii_lowercase().contains("gfm") || m.contains("Female"))
    {
        save.female = true;
    }
    Some(save)
}
