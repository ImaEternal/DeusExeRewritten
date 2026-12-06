//! Builds tiny synthetic Unreal packages so the parser is tested without
//! any retail game data.

pub(super) enum Prop<'a> {
    Int(&'a str, i32),
    Bool(&'a str),
    Obj(&'a str, i32),
    Str(&'a str, &'a str),
}

pub(super) struct Obj<'a> {
    pub class: &'a str,
    pub name: &'a str,
    pub props: Vec<Prop<'a>>,
}

fn compact(mut value: i32, out: &mut Vec<u8>) {
    let negative = value < 0;
    value = value.abs();
    let mut first = (value & 0x3f) as u8 | if negative { 0x80 } else { 0 };
    value >>= 6;
    if value != 0 {
        first |= 0x40;
    }
    out.push(first);
    while value != 0 {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
    }
}

#[derive(Default)]
struct Names(Vec<String>);

impl Names {
    fn id(&mut self, name: &str) -> i32 {
        let at = self.0.iter().position(|n| n == name).unwrap_or_else(|| {
            self.0.push(name.to_owned());
            self.0.len() - 1
        });
        at as i32
    }
}

fn tag(names: &mut Names, out: &mut Vec<u8>, name: &str, ty: u8, payload: &[u8], bool_flag: bool) {
    compact(names.id(name), out);
    out.push(ty | 5 << 4 | if bool_flag { 0x80 } else { 0 });
    out.push(payload.len() as u8);
    out.extend_from_slice(payload);
}

/// `objects` become exports 1..=n; references in `Prop::Obj` use those numbers.
pub(super) fn package(objects: &[Obj]) -> Vec<u8> {
    let mut names = Names::default();
    names.id("None");
    let mut classes: Vec<&str> = Vec::new();
    let mut bodies = Vec::new();
    for object in objects {
        if !classes.contains(&object.class) {
            classes.push(object.class);
        }
        let mut body = Vec::new();
        for prop in &object.props {
            match prop {
                Prop::Int(n, v) => tag(&mut names, &mut body, n, 2, &v.to_le_bytes(), false),
                Prop::Bool(n) => tag(&mut names, &mut body, n, 3, &[0], true),
                Prop::Obj(n, v) => {
                    let mut p = Vec::new();
                    compact(*v, &mut p);
                    tag(&mut names, &mut body, n, 5, &p, false);
                }
                Prop::Str(n, s) => {
                    let mut p = Vec::new();
                    compact(s.len() as i32 + 1, &mut p);
                    p.extend_from_slice(s.as_bytes());
                    p.push(0);
                    tag(&mut names, &mut body, n, 13, &p, false);
                }
            }
        }
        compact(names.id("None"), &mut body);
        bodies.push(body);
    }
    let class_names: Vec<i32> = classes.iter().map(|c| names.id(c)).collect();
    let object_names: Vec<i32> = objects.iter().map(|o| names.id(o.name)).collect();

    let mut out = vec![0u8; 36];
    let mut offsets = Vec::new();
    for body in &bodies {
        offsets.push(out.len());
        out.extend_from_slice(body);
    }
    let name_offset = out.len();
    for name in &names.0 {
        compact(name.len() as i32 + 1, &mut out);
        out.extend_from_slice(name.as_bytes());
        out.push(0);
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    let import_offset = out.len();
    for id in &class_names {
        compact(0, &mut out);
        compact(0, &mut out);
        out.extend_from_slice(&0i32.to_le_bytes());
        compact(*id, &mut out);
    }
    let export_offset = out.len();
    for (i, object) in objects.iter().enumerate() {
        let class = classes.iter().position(|c| *c == object.class).unwrap();
        compact(-(class as i32 + 1), &mut out);
        compact(0, &mut out);
        out.extend_from_slice(&0i32.to_le_bytes());
        compact(object_names[i], &mut out);
        out.extend_from_slice(&0u32.to_le_bytes());
        compact(bodies[i].len() as i32, &mut out);
        compact(offsets[i] as i32, &mut out);
    }
    let header = [
        0x9E2A_83C1u32,
        68,
        0,
        names.0.len() as u32,
        name_offset as u32,
        objects.len() as u32,
        export_offset as u32,
        classes.len() as u32,
        import_offset as u32,
    ];
    for (i, word) in header.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    out
}
