//! Windows INI reader/writer that preserves comments, ordering and encoding.
//!
//! Deus Ex reads its configuration with Unreal's `FConfigCacheIni`, which
//! compares sections and keys case-insensitively and keeps duplicate keys
//! (first match wins). This type reproduces those rules so files can be
//! edited without losing hand-written comments or layout.

#[derive(Clone, Debug, PartialEq, Eq)]
enum Line {
    Blank,
    Comment(String),
    Section(String),
    Key(String, String),
}

#[derive(Clone, Debug)]
pub struct Ini {
    lines: Vec<Line>,
    pub eol: &'static str,
    pub bom: bool,
    /// Bytes were not valid UTF-8, so they were read as Latin-1 and must be
    /// written back the same way to stay byte-compatible with the game.
    pub latin1: bool,
}

impl Default for Ini {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            eol: "\r\n",
            bom: false,
            latin1: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub section: &'a str,
    pub key: &'a str,
    pub value: &'a str,
}

impl Ini {
    pub fn parse(input: &str) -> Self {
        let (bom, body) = match input.strip_prefix('\u{feff}') {
            Some(rest) => (true, rest),
            None => (false, input),
        };
        let mut ini = Ini {
            lines: Vec::new(),
            eol: if body.contains("\r\n") { "\r\n" } else { "\n" },
            bom,
            latin1: false,
        };
        ini.load_body(body);
        ini
    }

    pub fn parse_bytes(bytes: &[u8]) -> Self {
        let (text, bom, latin1) = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            match std::str::from_utf8(rest) {
                Ok(s) => (s.to_owned(), true, false),
                Err(_) => (decode_latin1(rest), true, true),
            }
        } else {
            match std::str::from_utf8(bytes) {
                Ok(s) => (s.to_owned(), false, false),
                Err(_) => (decode_latin1(bytes), false, true),
            }
        };
        let mut ini = Ini::parse(&text);
        ini.bom = bom;
        ini.latin1 = latin1;
        ini.eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        ini
    }

    fn load_body(&mut self, body: &str) {
        if body.is_empty() {
            self.lines.clear();
            return;
        }
        self.lines = body.split('\n').map(parse_line).collect();
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        let mut current: Option<&str> = None;
        for line in &self.lines {
            match line {
                Line::Section(name) => current = Some(name),
                Line::Key(k, v)
                    if current.is_some_and(|s| s.eq_ignore_ascii_case(section))
                        && k.eq_ignore_ascii_case(key) =>
                {
                    return Some(v);
                }
                _ => {}
            }
        }
        None
    }

    /// Sets a key in the first matching section, keeping its position.
    /// Creates the section (and key) at the end of the file when missing.
    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        let mut start = None;
        let mut end = self.lines.len();
        for (i, line) in self.lines.iter().enumerate() {
            if let Line::Section(name) = line {
                match start {
                    None if name.eq_ignore_ascii_case(section) => start = Some(i),
                    None => {}
                    Some(_) => {
                        end = i;
                        break;
                    }
                }
            }
        }

        if let Some(start) = start {
            for i in start + 1..end {
                if let Line::Key(k, _) = &self.lines[i] {
                    if k.eq_ignore_ascii_case(key) {
                        self.lines[i] = Line::Key(key.to_owned(), value.to_owned());
                        return;
                    }
                }
            }
            let mut insert_at = end;
            while insert_at > start + 1
                && matches!(self.lines.get(insert_at - 1), Some(Line::Blank))
            {
                insert_at -= 1;
            }
            self.lines
                .insert(insert_at, Line::Key(key.to_owned(), value.to_owned()));
        } else {
            if !self.lines.is_empty() && !matches!(self.lines.last(), Some(Line::Blank)) {
                self.lines.push(Line::Blank);
            }
            self.lines.push(Line::Section(section.to_owned()));
            self.lines.push(Line::Key(key.to_owned(), value.to_owned()));
        }
    }

    /// Every key/value line in file order, with the section it belongs to.
    /// Duplicates are kept, which is how repeated `Plugin=` lines survive.
    pub fn entries(&self) -> impl Iterator<Item = Entry<'_>> {
        let mut section = "";
        self.lines.iter().filter_map(move |line| match line {
            Line::Section(name) => {
                section = name.as_str();
                None
            }
            Line::Key(key, value) => Some(Entry {
                section,
                key,
                value,
            }),
            _ => None,
        })
    }

    /// Replaces every occurrence of a repeated key, preserving the section's
    /// position and comments. Used for Unreal's multi-valued `Paths` entries.
    pub fn set_all(&mut self, section: &str, key: &str, values: &[String]) {
        let mut start = None;
        let mut end = self.lines.len();
        for (i, line) in self.lines.iter().enumerate() {
            if let Line::Section(name) = line {
                match start {
                    None if name.eq_ignore_ascii_case(section) => start = Some(i),
                    None => {}
                    Some(_) => {
                        end = i;
                        break;
                    }
                }
            }
        }

        let Some(start) = start else {
            if values.is_empty() {
                return;
            }
            if !self.lines.is_empty() && !matches!(self.lines.last(), Some(Line::Blank)) {
                self.lines.push(Line::Blank);
            }
            self.lines.push(Line::Section(section.to_owned()));
            for value in values {
                self.lines.push(Line::Key(key.to_owned(), value.clone()));
            }
            return;
        };

        let mut insert_at = None;
        let mut i = start + 1;
        while i < end {
            if let Line::Key(k, _) = &self.lines[i] {
                if k.eq_ignore_ascii_case(key) {
                    self.lines.remove(i);
                    end -= 1;
                    insert_at.get_or_insert(i);
                    continue;
                }
            }
            i += 1;
        }
        let at = insert_at.unwrap_or(end);
        for (offset, value) in values.iter().enumerate() {
            self.lines
                .insert(at + offset, Line::Key(key.to_owned(), value.clone()));
        }
    }

    pub fn section_names(&self) -> Vec<&str> {
        self.lines
            .iter()
            .filter_map(|line| match line {
                Line::Section(name) => Some(name.as_str()),
                _ => None,
            })
            .collect()
    }

    pub fn get_int(&self, section: &str, key: &str) -> Option<i64> {
        self.get(section, key)?.trim().parse().ok()
    }

    pub fn get_float(&self, section: &str, key: &str) -> Option<f32> {
        self.get(section, key)?.trim().parse().ok()
    }

    /// Unreal's `GetBool` only treats the literal `True` as true.
    pub fn get_bool(&self, section: &str, key: &str) -> Option<bool> {
        Some(self.get(section, key)?.trim().eq_ignore_ascii_case("true"))
    }

    pub fn set_bool(&mut self, section: &str, key: &str, value: bool) {
        self.set(section, key, if value { "True" } else { "False" });
    }

    pub fn set_int(&mut self, section: &str, key: &str, value: i64) {
        self.set(section, key, &value.to_string());
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = String::new();
        for (i, line) in self.lines.iter().enumerate() {
            if i > 0 {
                out.push_str(self.eol);
            }
            out.push_str(&render(line));
        }
        let mut bytes = if self.latin1 {
            encode_latin1(&out)
        } else {
            out.into_bytes()
        };
        if self.bom {
            let mut with_bom = vec![0xEF, 0xBB, 0xBF];
            with_bom.append(&mut bytes);
            return with_bom;
        }
        bytes
    }

    pub fn to_string_lossy(&self) -> String {
        let bytes = self.to_bytes();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

fn parse_line(raw: &str) -> Line {
    let line = raw.strip_suffix('\r').unwrap_or(raw);
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Line::Blank;
    }
    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some(name) = rest.strip_suffix(']') {
            return Line::Section(name.trim().to_owned());
        }
    }
    if trimmed.starts_with(';') || trimmed.starts_with('#') {
        return Line::Comment(line.to_owned());
    }
    if let Some((key, value)) = trimmed.split_once('=') {
        return Line::Key(key.trim().to_owned(), value.trim().to_owned());
    }
    Line::Comment(line.to_owned())
}

fn render(line: &Line) -> String {
    match line {
        Line::Blank => String::new(),
        Line::Comment(text) => text.clone(),
        Line::Section(name) => format!("[{name}]"),
        Line::Key(key, value) => format!("{key}={value}"),
    }
}

fn decode_latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

fn encode_latin1(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| if (c as u32) <= 0xFF { c as u8 } else { b'?' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "[WinDrv.WindowsClient]\r\nStartupFullscreen=False\r\n; keep me\r\nWindowedViewportX=800\r\nWindowedViewportX=640\r\n\r\n[Engine.Engine]\r\nGameRenderDevice=D3DDrv.D3DRenderDevice\r\n";

    #[test]
    fn first_duplicate_wins_and_lookup_is_case_insensitive() {
        let ini = Ini::parse(SAMPLE);
        assert_eq!(
            ini.get("windrv.windowsclient", "windowedviewportx"),
            Some("800")
        );
        assert_eq!(
            ini.get_bool("WinDrv.WindowsClient", "StartupFullscreen"),
            Some(false)
        );
    }

    #[test]
    fn set_updates_in_place_and_keeps_comments() {
        let mut ini = Ini::parse(SAMPLE);
        ini.set("WinDrv.WindowsClient", "WindowedViewportX", "1920");
        let text = ini.to_string_lossy();
        assert!(text.starts_with("[WinDrv.WindowsClient]\r\nStartupFullscreen=False\r\n; keep me\r\nWindowedViewportX=1920\r\n"));
        assert!(text.contains("WindowedViewportX=640"));
        assert!(text.contains("; keep me"));
    }

    #[test]
    fn set_appends_missing_key_and_section() {
        let mut ini = Ini::parse("[A]\nK=1\n");
        ini.set("A", "New", "2");
        ini.set("B", "X", "y");
        let text = ini.to_string_lossy();
        assert_eq!(text, "[A]\nK=1\nNew=2\n\n[B]\nX=y");
    }

    #[test]
    fn round_trips_crlf_and_latin1() {
        let bytes = b"[S]\r\nName=caf\xe9\r\n";
        let ini = Ini::parse_bytes(bytes);
        assert_eq!(ini.get("S", "Name"), Some("caf\u{e9}"));
        assert_eq!(ini.to_bytes(), bytes);
    }

    #[test]
    fn booleans_follow_unreal_rules() {
        let mut ini = Ini::default();
        ini.set_bool("S", "On", true);
        ini.set_bool("S", "Off", false);
        assert_eq!(ini.get("S", "On"), Some("True"));
        assert_eq!(ini.get("S", "Off"), Some("False"));
        ini.set("S", "Yes", "yes");
        assert_eq!(ini.get_bool("S", "Yes"), Some(false));
    }

    #[test]
    fn set_all_replaces_repeated_keys() {
        let mut ini =
            Ini::parse("[Core.System]\nPaths=..\\System\\*.u\nPaths=..\\Maps\\*.dx\nOther=1\n");
        ini.set_all(
            "Core.System",
            "Paths",
            &["..\\System\\*.u".into(), "..\\Mod\\*.u".into()],
        );
        let text = ini.to_string_lossy();
        assert_eq!(
            text.trim_end(),
            "[Core.System]\nPaths=..\\System\\*.u\nPaths=..\\Mod\\*.u\nOther=1"
        );
        ini.set_all("Core.System", "Paths", &[]);
        assert_eq!(ini.to_string_lossy().trim_end(), "[Core.System]\nOther=1");
    }

    #[test]
    fn empty_file_stays_empty() {
        let ini = Ini::parse_bytes(b"");
        assert_eq!(ini.to_bytes(), b"");
        assert_eq!(ini.get("A", "B"), None);
    }
}
