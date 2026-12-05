//! Command line handling shared by the launcher and the game entry point.

use std::ffi::OsString;

pub const ENV_LOCAL_DATA: &str = "DeusExeLocalData";
pub const ENV_GAME_NAME: &str = "DeusExeGameName";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub skip_dialog: bool,
    pub local_data: bool,
    pub game_name: String,
}

impl Options {
    /// Parses the arguments after the executable name. Both `-switch` and
    /// `/switch` are accepted, matching the engine's own parser.
    pub fn parse<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let args: Vec<String> = args.into_iter().map(|a| a.as_ref().to_owned()).collect();
        let mut opts = Options::default();
        let mut i = 0;
        while i < args.len() {
            if is_switch(&args[i], "skipdialog") {
                opts.skip_dialog = true;
            } else if is_switch(&args[i], "localdata") {
                opts.local_data = true;
            } else if is_switch(&args[i], "gamename") && i + 1 < args.len() {
                let value = &args[i + 1];
                if !value.starts_with('-') {
                    opts.game_name = sanitize_game_name(value);
                    i += 1;
                }
            }
            i += 1;
        }
        opts
    }

    /// The engine relaunches itself and rebuilds the command line without
    /// these options, so they are also persisted in the environment.
    pub fn apply_environment(&mut self, local_data: Option<OsString>, game_name: Option<OsString>) {
        if !self.local_data && local_data.is_some_and(|v| !v.is_empty()) {
            self.local_data = true;
        }
        if self.game_name.is_empty() {
            if let Some(name) = game_name {
                if let Some(name) = name.to_str() {
                    self.game_name = sanitize_game_name(name);
                }
            }
        }
    }
}

fn is_switch(arg: &str, name: &str) -> bool {
    let rest = arg
        .strip_prefix('-')
        .or_else(|| arg.strip_prefix('/'))
        .unwrap_or("");
    rest.eq_ignore_ascii_case(name)
}

/// Mirrors `Misc::GetGameName`: the name becomes a directory and file name,
/// so separators, control characters and reserved device names are removed.
pub fn sanitize_game_name(raw: &str) -> String {
    let mut name: String = raw
        .chars()
        .take(63)
        .map(|c| {
            if (c as u32) < 0x20 || "\\/:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();

    name = name.trim_end_matches(['.', ' ']).to_owned();

    if is_reserved_device_name(&name) {
        return String::new();
    }
    name
}

fn is_reserved_device_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("");
    if stem.is_empty() {
        return false;
    }
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    RESERVED.iter().any(|r| stem.eq_ignore_ascii_case(r))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_both_switch_styles_case_insensitively() {
        let opts = Options::parse(["-SkipDialog", "/LOCALDATA", "-gamename", "GMDX"]);
        assert!(opts.skip_dialog);
        assert!(opts.local_data);
        assert_eq!(opts.game_name, "GMDX");
    }

    #[test]
    fn gamename_needs_a_value_that_is_not_a_switch() {
        let opts = Options::parse(["-gamename", "-skipdialog"]);
        assert_eq!(opts.game_name, "");
        assert!(opts.skip_dialog);
    }

    #[test]
    fn sanitizes_names_like_windows_paths() {
        assert_eq!(
            sanitize_game_name("a/b\\c:d*e?f\"g<h>i|j"),
            "a_b_c_d_e_f_g_h_i_j"
        );
        assert_eq!(sanitize_game_name("name. "), "name");
        assert_eq!(sanitize_game_name("CON"), "");
        assert_eq!(sanitize_game_name("con.txt"), "");
        assert_eq!(sanitize_game_name("CONSOLE"), "CONSOLE");
        assert_eq!(sanitize_game_name(&"x".repeat(100)).len(), 63);
    }

    #[test]
    fn environment_survives_relaunch() {
        let mut opts = Options::default();
        opts.apply_environment(Some("1".into()), Some("GOTY".into()));
        assert!(opts.local_data);
        assert_eq!(opts.game_name, "GOTY");
    }
}
