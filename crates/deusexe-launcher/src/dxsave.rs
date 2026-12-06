//! Minimal Unreal Engine 1 package reader for Deus Ex `.dxs` saves.
//!
//! Reads the version-68 header, name/import/export tables and tagged properties.
//! That is enough to read `DeusExSaveInfo` and the saved PlayerPawn's
//! `MultiSkins`, mesh and stats.

#[derive(Debug, Default, Clone)]
pub struct ParsedSave {
    pub description: Option<String>,
    pub map_name: Option<String>,
    pub character: Option<String>,
    pub mesh: Option<String>,
    pub skins: Vec<String>,
    pub stats: Vec<(String, String)>,
    pub female: bool,
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }
    fn u8(&mut self) -> Option<u8> {
        let value = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(value)
    }
    fn u16(&mut self) -> Option<u16> {
        let bytes = self.data.get(self.pos..self.pos + 2)?;
        self.pos += 2;
        Some(u16::from_le_bytes(bytes.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        let bytes = self.data.get(self.pos..self.pos + 4)?;
        self.pos += 4;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    }
    fn i32(&mut self) -> Option<i32> {
        self.u32().map(|v| v as i32)
    }
    fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let bytes = self.data.get(self.pos..self.pos + count)?;
        self.pos += count;
        Some(bytes)
    }
    fn compact_index(&mut self) -> Option<i32> {
        let b = self.u8()? as i32;
        let negative = b & 0x80 != 0;
        let mut value = b & 0x3f;
        if b & 0x40 != 0 {
            let mut shift = 6;
            loop {
                let b = self.u8()? as i32;
                value |= (b & 0x7f).wrapping_shl(shift);
                shift += 7;
                if b & 0x80 == 0 || shift > 34 {
                    break;
                }
            }
        }
        Some(if negative {
            value.wrapping_neg()
        } else {
            value
        })
    }
    fn fstring(&mut self) -> Option<String> {
        let length = self.compact_index()?;
        if length < 0 {
            let bytes = self.take(length.unsigned_abs() as usize * 2)?;
            return Some(
                bytes
                    .chunks_exact(2)
                    .map(|c| c[0] as char)
                    .collect::<String>()
                    .split('\0')
                    .next()
                    .unwrap_or("")
                    .to_owned(),
            );
        }
        if length == 0 {
            return Some(String::new());
        }
        let bytes = self.take(length as usize)?;
        let bytes = bytes.strip_suffix(&[0]).unwrap_or(bytes);
        Some(bytes.iter().map(|&b| b as char).collect())
    }
}

struct Import {
    object: String,
}

struct Export {
    class_index: i32,
    name: String,
    flags: u32,
    size: usize,
    offset: usize,
}

struct Package<'a> {
    names: Vec<String>,
    imports: Vec<Import>,
    exports: Vec<Export>,
    data: &'a [u8],
}

impl Package<'_> {
    fn class_name(&self, index: i32) -> String {
        if index > 0 {
            self.exports
                .get(index as usize - 1)
                .map(|e| e.name.clone())
                .unwrap_or_default()
        } else if index < 0 {
            self.imports
                .get((-index) as usize - 1)
                .map(|i| i.object.clone())
                .unwrap_or_default()
        } else {
            "Class".into()
        }
    }

    fn object_name(&self, index: i32) -> String {
        if index > 0 {
            self.exports
                .get(index as usize - 1)
                .map(|e| e.name.clone())
                .unwrap_or_default()
        } else if index < 0 {
            self.imports
                .get((-index) as usize - 1)
                .map(|i| i.object.clone())
                .unwrap_or_default()
        } else {
            "None".into()
        }
    }
}

#[derive(Debug)]
enum Value {
    Int(i32),
    Float(f32),
    Bool(bool),
    Str(String),
    Object(i32),
    Other,
}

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
    if name_count > 1_000_000 || export_count > 1_000_000 || import_count > 1_000_000 {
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
    let mut player_name = None;
    for export in &package.exports {
        if export.size == 0 || export.offset + export.size > bytes.len() {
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
                    }
                }
            }
        }
        if is_replication {
            for (name, value) in &props {
                if name.eq_ignore_ascii_case("PlayerName") {
                    if let Value::Str(text) = value {
                        if !text.is_empty() {
                            player_name = Some(text.clone());
                        }
                    }
                }
            }
        }
        if is_player {
            found_player = true;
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

fn read_properties(package: &Package, export: &Export) -> Option<Vec<(String, Value)>> {
    let data = &package.data[export.offset..export.offset + export.size];
    let mut reader = Reader::new(data, 0);
    if export.flags & 0x0200_0000 != 0 {
        let node = reader.compact_index()?;
        let _state = reader.compact_index()?;
        reader.take(8)?;
        reader.take(4)?;
        if node != 0 {
            reader.compact_index()?;
        }
    }

    let mut props = Vec::new();
    for _ in 0..20_000 {
        let name_index = reader.compact_index()?;
        let name = package.names.get(name_index.max(0) as usize)?.clone();
        if name == "None" {
            break;
        }
        let info = reader.u8()?;
        let ty = info & 0x0f;
        let size_class = (info >> 4) & 0x07;
        let is_array = info & 0x80 != 0;
        if ty == 10 {
            reader.compact_index()?;
        }
        let size = match size_class {
            0 => 1,
            1 => 2,
            2 => 4,
            3 => 12,
            4 => 16,
            5 => reader.u8()? as usize,
            6 => reader.u16()? as usize,
            7 => reader.u32()? as usize,
            _ => return None,
        };
        if is_array && ty != 3 {
            array_index(&mut reader)?;
        }
        let payload = reader.take(size)?;
        let mut value_reader = Reader::new(payload, 0);
        let value = match ty {
            2 => Value::Int(value_reader.i32()?),
            3 => Value::Bool(is_array),
            4 => Value::Float(value_reader.f32()?),
            5 | 8 => Value::Object(value_reader.compact_index()?),
            6 => {
                let index = value_reader.compact_index()?;
                Value::Str(
                    package
                        .names
                        .get(index.max(0) as usize)
                        .cloned()
                        .unwrap_or_default(),
                )
            }
            7 | 13 => Value::Str(value_reader.fstring()?),
            1 => Value::Int(value_reader.u8()? as i32),
            _ => Value::Other,
        };
        props.push((name, value));
    }
    Some(props)
}

fn array_index(reader: &mut Reader) -> Option<u32> {
    let b = reader.u8()? as u32;
    if b < 0x80 {
        Some(b)
    } else if b & 0xc0 == 0x80 {
        let b2 = reader.u8()? as u32;
        Some(((b & 0x3f) << 8) | b2)
    } else {
        let b2 = reader.u8()? as u32;
        let b3 = reader.u8()? as u32;
        let b4 = reader.u8()? as u32;
        Some(((b & 0x3f) << 24) | (b2 << 16) | (b3 << 8) | b4)
    }
}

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
}
