use crate::*;

/// Picks the newest readable save across every place the game may keep them.
pub(crate) fn load_latest_profile(
    paths: &GamePaths,
    game_root: &Path,
    override_dir: Option<&Path>,
) -> Option<save::SaveProfile> {
    // An explicitly chosen folder is authoritative; only fall back to
    // discovery when it contains no readable save.
    if let Some(dir) = override_dir
        && let Some(profile) = save::latest(dir)
    {
        return Some(profile);
    }
    if let Some(dir) = std::env::var_os("DEUSEXE_SAVE_DIR")
        && let Some(profile) = save::latest(Path::new(&dir))
    {
        return Some(profile);
    }
    let mut candidates = Vec::new();
    candidates.push(paths.data_dir_or_game_root().join("Save"));
    candidates.push(game_root.join("Save"));
    if let Some(documents) = dirs::document_dir() {
        candidates.push(documents.join("Deus Ex").join("Save"));
        candidates.push(documents.join("My Games").join("Deus Ex").join("Save"));
    }
    // Steam Cloud copies live under userdata/<id>/<appid>/remote.
    for root in platform::steam_roots() {
        if let Ok(users) = std::fs::read_dir(root.join("userdata")) {
            for user in users.flatten() {
                candidates.push(user.path().join("6910").join("remote").join("Save"));
            }
        }
    }
    candidates.sort();
    candidates.dedup();
    candidates
        .iter()
        .filter_map(|dir| save::latest(dir))
        .max_by_key(|profile| profile.modified)
}

pub(crate) fn load_saved_game_dir(path: &Path) -> Option<PathBuf> {
    let ini = read_ini(path)?;
    let value = ini.get("Launcher", "GameDir")?;
    (!value.trim().is_empty()).then(|| PathBuf::from(value.trim()))
}

pub(crate) fn save_launcher_dir(path: &Path, game_root: &Path) -> std::io::Result<()> {
    let mut ini = read_ini(path).unwrap_or_default();
    ini.set("Launcher", "GameDir", &game_root.display().to_string());
    write_ini(path, &ini)
}

pub(crate) fn launcher_value(path: &Path, key: &str) -> Option<String> {
    let ini = read_ini(path)?;
    ini.get("Launcher", key)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

pub(crate) fn save_launcher_settings(
    path: &Path,
    game_root: &Path,
    save_dir: &str,
    config_file: &str,
) -> std::io::Result<()> {
    let mut ini = read_ini(path).unwrap_or_default();
    ini.set("Launcher", "GameDir", &game_root.display().to_string());
    ini.set("Launcher", "SaveDir", save_dir.trim());
    ini.set("Launcher", "ConfigFile", config_file.trim());
    write_ini(path, &ini)
}

pub(crate) fn load_settings(paths: &GamePaths) -> Settings {
    let system = read_ini(&paths.system_ini).unwrap_or_default();
    let user = read_ini(&paths.user_ini).unwrap_or_default();
    Settings::load(&system, &user)
}

pub(crate) fn load_data_dirs(paths: &GamePaths, game_root: &Path) -> (Vec<DirRow>, Vec<String>) {
    let system = read_ini(&paths.system_ini).unwrap_or_default();
    let defaults = read_ini(&paths.system_dir.join("Default.ini"))
        .map(|ini| datadirs::default_paths(&ini))
        .unwrap_or_default();
    let current = datadirs::current_paths(&system);
    let ints = datadirs::current_int_paths(&system);
    let all: Vec<&String> = current.iter().chain(ints.iter()).collect();

    let mut rows: Vec<DirRow> = datadirs::scan(game_root)
        .into_iter()
        .map(|candidate| DirRow {
            checked: candidate
                .entries
                .iter()
                .any(|entry| all.iter().any(|value| value.eq_ignore_ascii_case(entry))),
            dir: candidate.dir,
            entries: candidate.entries,
        })
        .collect();
    for entry in all {
        if defaults.iter().any(|d| d.eq_ignore_ascii_case(entry)) {
            continue;
        }
        if rows
            .iter()
            .any(|row| row.entries.iter().any(|e| e.eq_ignore_ascii_case(entry)))
        {
            continue;
        }
        rows.push(DirRow {
            dir: entry.clone(),
            entries: vec![entry.clone()],
            checked: true,
        });
    }
    (rows, defaults)
}

pub(crate) fn read_ini(path: &Path) -> Option<Ini> {
    std::fs::read(path).ok().map(|b| Ini::parse_bytes(&b))
}

pub(crate) fn write_ini(path: &Path, ini: &Ini) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // Write beside the target and rename over it, so a crash mid-write can
    // never leave a truncated DeusEx.ini. Resolve links so they survive.
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let temp = target.with_file_name(name);
    std::fs::write(&temp, ini.to_bytes())?;
    if std::fs::rename(&temp, &target).is_err() {
        // Antivirus or indexers can briefly lock the file on Windows; a
        // plain write is no worse than what we did before.
        let result = std::fs::write(&target, ini.to_bytes());
        let _ = std::fs::remove_file(&temp);
        return result;
    }
    Ok(())
}

/// Does this DeusEx.exe have the replacement launcher's borderless mode?
/// The stock exe never reads that setting, so borderless needs another route.
pub(crate) fn exe_supports_borderless(exe: &Path) -> bool {
    let Ok(bytes) = std::fs::read(exe) else {
        return false;
    };
    const KEY: &str = "BorderlessFullscreenWindow";
    let wide: Vec<u8> = KEY.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    [KEY.as_bytes(), wide.as_slice()]
        .iter()
        .any(|needle| bytes.windows(needle.len()).any(|w| w == *needle))
}

/// The game's own exe has no borderless or automatic FOV, so those are
/// translated: borderless becomes fullscreen at the same size, and the
/// widescreen field of view is worked out here.
pub(crate) fn persist(
    paths: &GamePaths,
    settings: &Settings,
    replacement_exe: bool,
) -> std::io::Result<()> {
    let mut settings = settings.clone();
    if !replacement_exe && settings.borderless {
        settings.borderless = false;
        settings.fullscreen = true;
    }
    let settings = &settings;
    let mut system = read_ini(&paths.system_ini).unwrap_or_default();
    let mut user = read_ini(&paths.user_ini).unwrap_or_default();
    settings.save(&mut system, &mut user);
    if !replacement_exe && settings.auto_fov {
        let fov = deusexe_core::fov::calc_fov(
            settings.res_x,
            settings.res_y,
            deusexe_core::fov::DEFAULT_FOV,
        );
        let text = format!("{}", (fov * 1000.0).round() / 1000.0);
        user.set(deusexe_core::settings::PLAYER_PAWN, "DesiredFOV", &text);
        user.set(deusexe_core::settings::PLAYER_PAWN, "DefaultFOV", &text);
    }
    write_ini(&paths.system_ini, &system)?;
    write_ini(&paths.user_ini, &user)?;
    let dxvk_path = paths.system_dir.join("dxvk.conf");
    if dxvk_path.exists() {
        let content = std::fs::read(&dxvk_path)?;
        let text = String::from_utf8_lossy(&content);
        let updated = dxvk::update(&text, settings.fps_limit as i64);
        if updated != text {
            std::fs::write(&dxvk_path, updated)?;
        }
    }
    Ok(())
}

pub(crate) fn display_resolutions() -> Vec<(u32, u32)> {
    #[cfg(windows)]
    {
        deusexe_win::resolutions()
    }
    #[cfg(not(windows))]
    {
        deusexe_core::display::fallback_resolutions()
    }
}

/// First plausible mod entry point, skipping installers and uninstallers.
pub(crate) fn mod_executable(dir: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                && !path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                    let n = n.to_ascii_lowercase();
                    n.contains("unins") || n.contains("setup") || n.contains("install")
                })
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

/// Records that the first-run intro has played.
pub(crate) fn mark_intro_seen(path: &Path) {
    let mut ini = read_ini(path).unwrap_or_default();
    ini.set("Launcher", "IntroSeen", "1");
    let _ = write_ini(path, &ini);
}

/// `launcher.ini`, in the user's config folder (beside the exe as a fallback).
pub(crate) fn launcher_ini() -> PathBuf {
    dirs::config_dir()
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf))
        })
        .unwrap_or_else(|| PathBuf::from("."))
        .join("DeusExe")
        .join("launcher.ini")
}

/// Sets one `[Launcher]` key in `launcher.ini`.
pub(crate) fn set_launcher_value(path: &Path, key: &str, value: &str) {
    let mut ini = read_ini(path).unwrap_or_default();
    ini.set("Launcher", key, value);
    let _ = write_ini(path, &ini);
}

pub(crate) fn desktop_size() -> Option<(u32, u32)> {
    #[cfg(windows)]
    {
        deusexe_win::desktop_size()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(test)]
mod borderless_tests {
    use super::*;

    #[test]
    fn replacement_exe_is_told_apart_by_its_setting_name() {
        let dir = std::env::temp_dir().join(format!("deusexe-exe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let stock = dir.join("stock.exe");
        let new = dir.join("new.exe");
        std::fs::write(&stock, b"MZ nothing here").unwrap();
        let wide: Vec<u8> = "BorderlessFullscreenWindow"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        std::fs::write(&new, [b"MZ".as_slice(), &wide].concat()).unwrap();
        assert!(!exe_supports_borderless(&stock));
        assert!(exe_supports_borderless(&new));
        let _ = std::fs::remove_dir_all(dir);
    }
}
