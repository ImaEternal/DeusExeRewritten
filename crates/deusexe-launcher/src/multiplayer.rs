//! One-click multiplayer setup. Every ini value it changes is recorded, so
//! the setup can be undone exactly.

use deusexe_core::Ini;

/// The GameSpy master server is gone; 333networks answers the same protocol.
const MASTER_OLD: &str = "master0.gamespy.com";
const MASTER_NEW: &str = "master.333networks.com";
const PLAYER: &str = "Engine.Player";
const INPUT: &str = "Extension.InputExt";
/// Belt slot 9 holds the medkit; the bind uses it and returns to the weapon.
const MEDKIT_COMMAND: &str = "ActivateBelt 9|onrelease ParseLeftClick";

#[derive(Clone)]
pub(crate) struct Options {
    pub(crate) master: bool,
    pub(crate) name: String,
    pub(crate) netspeed: u32,
    pub(crate) medbind: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            master: true,
            name: String::new(),
            netspeed: 20_000,
            medbind: "F9".into(),
        }
    }
}

impl Options {
    /// Why these options cannot be written, if they cannot.
    pub(crate) fn problem(&self) -> Option<&'static str> {
        let name = self.name.trim();
        if name.chars().count() > 32 || name.chars().any(|c| c.is_control() || c == '=' || c == '?')
        {
            return Some(
                "The player name must be 32 characters or fewer and cannot contain '=' or '?'.",
            );
        }
        if !(2_600..=100_000).contains(&self.netspeed) {
            return Some("Net speed must be between 2600 and 100000.");
        }
        let key = self.medbind.trim();
        if !key.is_empty() && !(key.len() <= 16 && key.chars().all(|c| c.is_ascii_alphanumeric())) {
            return Some("The medkit key must be a key name such as F9 or H.");
        }
        None
    }
}

/// Which ini a change lives in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum File {
    System,
    User,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Change {
    /// A single value, with what it was before (`None` when it was absent).
    Set {
        file: File,
        section: String,
        key: String,
        old: Option<String>,
        new: String,
    },
    /// A repeated key whose values mentioned the dead master server.
    Master { section: String, key: String },
}

fn set(ini: &mut Ini, file: File, section: &str, key: &str, new: &str, out: &mut Vec<Change>) {
    let old = ini.get(section, key).map(str::to_owned);
    if old.as_deref() == Some(new) {
        return;
    }
    ini.set(section, key, new);
    out.push(Change::Set {
        file,
        section: section.to_owned(),
        key: key.to_owned(),
        old,
        new: new.to_owned(),
    });
}

/// Writes the options into the two inis and returns what changed.
pub(crate) fn apply(
    system: &mut Ini,
    user: &mut Ini,
    options: &Options,
) -> Result<Vec<Change>, String> {
    let mut changes = Vec::new();
    if options.master {
        let mut keys: Vec<(String, String)> = Vec::new();
        for entry in system.entries().filter(|e| e.value.contains(MASTER_OLD)) {
            let pair = (entry.section.to_owned(), entry.key.to_owned());
            if !keys.contains(&pair) {
                keys.push(pair);
            }
        }
        for (section, key) in keys {
            // Rewrite the whole repeated key so lines for other servers stay.
            let values: Vec<String> = system
                .entries()
                .filter(|e| e.section == section && e.key == key)
                .map(|e| e.value.replace(MASTER_OLD, MASTER_NEW))
                .collect();
            system.set_all(&section, &key, &values);
            changes.push(Change::Master { section, key });
        }
    }
    let name = options.name.trim();
    if !name.is_empty() {
        set(system, File::System, "URL", "Name", name, &mut changes);
    }
    let speed = options.netspeed.to_string();
    for key in ["ConfiguredInternetSpeed", "ConfiguredLanSpeed"] {
        set(system, File::System, PLAYER, key, &speed, &mut changes);
    }
    let bind = options.medbind.trim();
    if !bind.is_empty() {
        if user
            .get(INPUT, bind)
            .is_some_and(|v| !v.is_empty() && v != MEDKIT_COMMAND)
        {
            return Err(format!(
                "{bind} is already bound to something else; pick another medkit key."
            ));
        }
        set(user, File::User, INPUT, bind, MEDKIT_COMMAND, &mut changes);
    }
    Ok(changes)
}

/// Puts back what [`apply`] changed, leaving anything the user has since
/// changed by hand alone.
pub(crate) fn revert(system: &mut Ini, user: &mut Ini, changes: &[Change]) {
    for change in changes {
        match change {
            Change::Master { section, key } => {
                let values: Vec<String> = system
                    .entries()
                    .filter(|e| e.section == section && e.key == key)
                    .map(|e| e.value.replace(MASTER_NEW, MASTER_OLD))
                    .collect();
                system.set_all(section, key, &values);
            }
            Change::Set {
                file,
                section,
                key,
                old,
                new,
            } => {
                let ini = match file {
                    File::System => &mut *system,
                    File::User => &mut *user,
                };
                if ini.get(section, key) == Some(new.as_str()) {
                    ini.set(section, key, old.as_deref().unwrap_or(""));
                }
            }
        }
    }
}

pub(crate) fn encode(changes: &[Change]) -> String {
    let mut text = String::new();
    for change in changes {
        match change {
            Change::Master { section, key } => text.push_str(&format!("M\t{section}\t{key}\n")),
            Change::Set {
                file,
                section,
                key,
                old,
                new,
            } => {
                let file = if *file == File::User { "U" } else { "S" };
                let old = old.as_ref().map_or("!".to_owned(), |v| format!("={v}"));
                text.push_str(&format!("{file}\t{section}\t{key}\t{old}\t{new}\n"));
            }
        }
    }
    text
}

pub(crate) fn patch_line(id: &str) -> String {
    format!("P\t{id}\n")
}

pub(crate) fn decode_patches(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.strip_prefix("P\t"))
        .map(str::to_owned)
        .collect()
}

pub(crate) fn decode(text: &str) -> Vec<Change> {
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            match f.as_slice() {
                ["M", section, key] => Some(Change::Master {
                    section: (*section).to_owned(),
                    key: (*key).to_owned(),
                }),
                [file @ ("S" | "U"), section, key, old, new] => Some(Change::Set {
                    file: if *file == "U" {
                        File::User
                    } else {
                        File::System
                    },
                    section: (*section).to_owned(),
                    key: (*key).to_owned(),
                    old: old.strip_prefix('=').map(str::to_owned),
                    new: (*new).to_owned(),
                }),
                _ => None,
            }
        })
        .collect()
}

/// Whether the setup can be used with `engine`, and if not, why. The setup
/// edits the original game's ini files and adds files built for the original
/// `DeusEx.exe`; nothing here has been verified on the others.
pub(crate) fn engine_support(engine: &str) -> Result<(), &'static str> {
    match engine {
        crate::engines::ORIGINAL => Ok(()),
        "dxrust" => Err(
            "DX Rust is a single-player rewrite with no multiplayer, and it does not load \
             the UnrealScript or renderer files this setup installs.",
        ),
        "surreal" => Err(
            "Surreal Engine has no known multiplayer support, and it does not use the old \
             renderer files or the ini settings this setup changes.",
        ),
        "opende" => Err(
            "OpenDE has no known multiplayer support, and it is not known to read the ini \
             settings or load the files this setup installs.",
        ),
        _ => Err(
            "This engine has not been verified to read the ini settings or load the \
             UnrealScript and renderer files this setup installs.",
        ),
    }
}

/// Makes a desktop shortcut that starts the game with `-localdata`, so its
/// settings and saves stay in the game folder where this launcher edits them.
#[cfg(windows)]
pub(crate) fn create_shortcut(
    exe: &std::path::Path,
    name: &str,
    args: &str,
    icon: &std::path::Path,
) -> Result<(), String> {
    use deusexe_modkit::download::quiet;
    let script = "$d=[Environment]::GetFolderPath('Desktop');\
        $s=(New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $d ($env:DX_NAME+'.lnk')));\
        $s.TargetPath=$env:DX_EXE;$s.Arguments=$env:DX_ARGS;$s.IconLocation=$env:DX_ICON+',0';\
        $s.WorkingDirectory=Split-Path $env:DX_EXE;$s.Save()";
    let output = quiet(&mut std::process::Command::new("powershell"))
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("DX_EXE", exe)
        .env("DX_NAME", name)
        .env("DX_ARGS", args)
        .env("DX_ICON", icon)
        .output()
        .map_err(|e| format!("could not run PowerShell: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

#[cfg(not(windows))]
pub(crate) fn create_shortcut(
    _exe: &std::path::Path,
    _name: &str,
    _args: &str,
    _icon: &std::path::Path,
) -> Result<(), String> {
    Err("Desktop shortcuts are only made on Windows.".into())
}

/// Removes the shortcut [`create_shortcut`] made, if it is there.
#[cfg(windows)]
pub(crate) fn remove_shortcut(name: &str) {
    use deusexe_modkit::download::quiet;
    let script = "$d=[Environment]::GetFolderPath('Desktop');\
        Remove-Item -LiteralPath (Join-Path $d ($env:DX_NAME+'.lnk')) -ErrorAction SilentlyContinue";
    let _ = quiet(&mut std::process::Command::new("powershell"))
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("DX_NAME", name)
        .output();
}

#[cfg(not(windows))]
pub(crate) fn remove_shortcut(_name: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    const SYSTEM: &str = "[URL]\nName=Player\n\n[Engine.Player]\nConfiguredInternetSpeed=10000\n\n\
        [DeusEx.DeusExGameEngine]\nServerActors=IpServer.UdpServerUplink MasterServerAddress=master.deusexnetwork.com\n\
        ServerActors=IpServer.UdpServerUplink MasterServerAddress=master0.gamespy.com MasterServerPort=27900\n\n\
        [DeusEx.MenuScreenJoinGame]\nMasterServerAddress=master0.gamespy.com\n";

    fn options() -> Options {
        Options {
            name: "Agent".into(),
            ..Options::default()
        }
    }

    #[test]
    fn apply_changes_only_what_it_should() {
        let mut system = Ini::parse(SYSTEM);
        let mut user = Ini::parse("[Extension.InputExt]\nF9=\n");
        apply(&mut system, &mut user, &options()).unwrap();
        assert_eq!(system.get("URL", "Name"), Some("Agent"));
        assert_eq!(system.get(PLAYER, "ConfiguredInternetSpeed"), Some("20000"));
        assert_eq!(system.get(PLAYER, "ConfiguredLanSpeed"), Some("20000"));
        assert_eq!(
            system.get("DeusEx.MenuScreenJoinGame", "MasterServerAddress"),
            Some(MASTER_NEW)
        );
        let actors: Vec<_> = system
            .entries()
            .filter(|e| e.key == "ServerActors")
            .map(|e| e.value.to_owned())
            .collect();
        assert_eq!(actors.len(), 2);
        assert!(actors[0].contains("master.deusexnetwork.com"));
        assert!(actors[1].contains(MASTER_NEW) && !actors[1].contains(MASTER_OLD));
        assert_eq!(user.get(INPUT, "F9"), Some(MEDKIT_COMMAND));
    }

    #[test]
    fn revert_restores_the_original_files() {
        let mut system = Ini::parse(SYSTEM);
        let mut user = Ini::parse("[Extension.InputExt]\nF9=\n");
        let changes = apply(&mut system, &mut user, &options()).unwrap();
        let changes = decode(&encode(&changes));
        revert(&mut system, &mut user, &changes);
        assert_eq!(system.get("URL", "Name"), Some("Player"));
        assert_eq!(system.get(PLAYER, "ConfiguredInternetSpeed"), Some("10000"));
        assert!(system.to_string_lossy().contains(MASTER_OLD));
        assert!(!system.to_string_lossy().contains(MASTER_NEW));
        assert_eq!(user.get(INPUT, "F9"), Some(""));
    }

    #[test]
    fn revert_leaves_values_changed_since_alone() {
        let mut system = Ini::parse(SYSTEM);
        let mut user = Ini::default();
        let changes = apply(&mut system, &mut user, &options()).unwrap();
        system.set("URL", "Name", "Someone Else");
        revert(&mut system, &mut user, &changes);
        assert_eq!(system.get("URL", "Name"), Some("Someone Else"));
    }

    #[test]
    fn bad_options_are_rejected() {
        let mut o = options();
        assert!(o.problem().is_none());
        o.name = "a=b".into();
        assert!(o.problem().is_some());
        o.name = "ok".into();
        o.netspeed = 5;
        assert!(o.problem().is_some());
        o.netspeed = 20_000;
        o.medbind = "F9\nEvil=1".into();
        assert!(o.problem().is_some());
    }

    #[test]
    fn only_the_original_engine_is_supported() {
        assert!(engine_support(crate::engines::ORIGINAL).is_ok());
        for id in ["dxengine", "dxrust", "surreal", "opende"] {
            assert!(engine_support(id).is_err(), "{id}");
        }
    }
}
