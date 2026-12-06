//! Byte reader, package tables and tagged-property decoding.

pub(super) struct Reader<'a> {
    pub(super) data: &'a [u8],
    pub(super) pos: usize,
}

impl<'a> Reader<'a> {
    pub(super) fn new(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }
    pub(super) fn u8(&mut self) -> Option<u8> {
        let value = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(value)
    }
    pub(super) fn u16(&mut self) -> Option<u16> {
        let bytes = self.data.get(self.pos..self.pos.checked_add(2)?)?;
        self.pos += 2;
        Some(u16::from_le_bytes(bytes.try_into().ok()?))
    }
    pub(super) fn u32(&mut self) -> Option<u32> {
        let bytes = self.data.get(self.pos..self.pos.checked_add(4)?)?;
        self.pos += 4;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    }
    pub(super) fn i32(&mut self) -> Option<i32> {
        self.u32().map(|v| v as i32)
    }
    pub(super) fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }
    pub(super) fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let bytes = self.data.get(self.pos..self.pos.checked_add(count)?)?;
        self.pos += count;
        Some(bytes)
    }
    pub(super) fn compact_index(&mut self) -> Option<i32> {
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
    pub(super) fn fstring(&mut self) -> Option<String> {
        let length = self.compact_index()?;
        if length < 0 {
            let bytes = self.take((length.unsigned_abs() as usize).checked_mul(2)?)?;
            return Some(
                bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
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

pub(super) struct Import {
    pub(super) object: String,
}

pub(super) struct Export {
    pub(super) class_index: i32,
    pub(super) name: String,
    pub(super) flags: u32,
    pub(super) size: usize,
    pub(super) offset: usize,
}

pub(super) struct Package<'a> {
    pub(super) names: Vec<String>,
    pub(super) imports: Vec<Import>,
    pub(super) exports: Vec<Export>,
    pub(super) data: &'a [u8],
}

impl Package<'_> {
    pub(super) fn class_name(&self, index: i32) -> String {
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

    pub(super) fn object_name(&self, index: i32) -> String {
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
pub(super) enum Value {
    Int(i32),
    Float(f32),
    Bool(bool),
    Str(String),
    Object(i32),
    Other,
}

pub(super) fn read_properties(package: &Package, export: &Export) -> Option<Vec<(String, Value)>> {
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

pub(super) fn array_index(reader: &mut Reader) -> Option<u32> {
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
