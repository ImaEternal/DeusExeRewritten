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
    let mut settings = Settings::load(&system, &user);
    // On first launch before [DeusExe] is written, auto-detect native monitor
    // resolution and apply launcher defaults (OpenGL, fullscreen, 1x GUI).
    let first_run = system
        .get_int(deusexe_core::settings::PROJECT, "GUIScalingFix")
        .is_none()
        && system
            .get_int(deusexe_core::settings::PROJECT, "FPSLimit")
            .is_none();
    if first_run {
        if let Some((w, h)) = display_resolutions().last().copied() {
            settings.res_x = w;
            settings.res_y = h;
        }
        settings.fullscreen = true;
        settings.gui_scale = 1;
        settings.renderer = deusexe_core::settings::DEFAULT_RENDERER.into();
    }
    settings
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

fn exe_contains_setting(exe: &Path, key: &str) -> bool {
    let Ok(bytes) = std::fs::read(exe) else {
        return false;
    };
    let wide: Vec<u8> = key.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    [key.as_bytes(), wide.as_slice()]
        .iter()
        .any(|needle| bytes.windows(needle.len()).any(|w| w == *needle))
}

/// Does this DeusEx.exe have the replacement launcher's borderless mode?
/// The stock exe never reads that setting, so borderless needs another route.
pub(crate) fn exe_supports_borderless(exe: &Path) -> bool {
    exe_contains_setting(exe, "BorderlessFullscreenWindow")
}

/// Does this DeusEx.exe support Kentie's `[DeusExe] GUIScalingFix`?
pub(crate) fn exe_supports_gui_scale(exe: &Path) -> bool {
    exe_contains_setting(exe, "GUIScalingFix")
}

/// All `.ini` files that should receive display/renderer/GUI settings for the
/// active DX version / mod / config override.
pub(crate) fn target_inis(
    paths: &GamePaths,
    game_root: &Path,
    active_mod: &str,
    config_file: &str,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let primary = if !config_file.trim().is_empty() {
        PathBuf::from(config_file.trim())
    } else {
        paths.system_ini.clone()
    };
    out.push(primary);
    let mod_name = active_mod.trim();
    if !mod_name.is_empty() {
        for cand in [
            paths.system_dir.join(format!("{mod_name}.ini")),
            game_root.join(mod_name).join("System").join(format!("{mod_name}.ini")),
        ] {
            if cand.is_file() && !out.iter().any(|p| p == &cand) {
                out.push(cand);
            }
        }
    }
    if let Some(data_dir) = &paths.data_dir {
        let docs_ini = data_dir.join("System").join(deusexe_core::paths::SYSTEM_INI);
        if docs_ini.is_file() && !out.iter().any(|p| p == &docs_ini) {
            out.push(docs_ini);
        }
    }
    out
}

pub(crate) fn sync_dxrust_settings(settings: &Settings, extra_path: Option<&Path>) {
    let Some(cfg_root) = dirs::config_dir() else {
        return;
    };
    let path = cfg_root.join("dxview").join("settings.txt");
    let source = if path.is_file() {
        &path
    } else if let Some(p) = extra_path.filter(|p| p.is_file()) {
        p
    } else {
        &path
    };
    let mut lines: Vec<String> = std::fs::read_to_string(source)
        .map(|s| s.lines().map(str::to_owned).collect())
        .unwrap_or_default();
    let mut upsert = |key: &str, val: String| {
        let prefix = format!("{key}=");
        if let Some(line) = lines.iter_mut().find(|l| l.starts_with(&prefix)) {
            *line = format!("{key}={val}");
        } else {
            lines.push(format!("{key}={val}"));
        }
    };
    let display_mode = if settings.borderless {
        2
    } else if settings.fullscreen {
        0
    } else {
        1
    };
    let hud_scale = match settings.gui_scale {
        0 | 1 => 0,
        2 => 1,
        _ => 2,
    };
    upsert("DisplayMode", display_mode.to_string());
    upsert("FullScreen", if settings.fullscreen { "1" } else { "0" }.into());
    upsert("HUDScale", hud_scale.to_string());
    upsert("AutoFOV", if settings.auto_fov { "1" } else { "0" }.into());
    upsert("FOV", format!("{}", settings.fov));
    upsert("DetailTextures", if settings.detail_textures { "1" } else { "0" }.into());
    upsert("FPSLimit", settings.fps_limit.max(0).to_string());
    let body = lines.join("\n") + "\n";
    for target in std::iter::once(path.as_path()).chain(extra_path) {
        if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(target, &body);
    }
}

/// Saves settings to the active INI(s) and engine-specific config targets.
pub(crate) fn persist(
    paths: &GamePaths,
    game_root: &Path,
    config_file: &str,
    settings: &Settings,
    active_engine: &str,
    replacement_exe: bool,
) -> std::io::Result<()> {
    let mut settings = settings.clone();
    if active_engine == crate::engines::ORIGINAL && !replacement_exe && settings.borderless {
        settings.borderless = false;
        settings.fullscreen = true;
    }
    let settings = &settings;
    let mut user = read_ini(&paths.user_ini).unwrap_or_default();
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
    for ini_path in target_inis(paths, game_root, &settings.active_mod, config_file) {
        let mut system = read_ini(&ini_path).unwrap_or_default();
        settings.save(&mut system, &mut user);
        if active_engine == "opende" {
            system.set_int(
                deusexe_core::settings::WINDRV,
                "UIScale",
                settings.gui_scale.min(4) as i64,
            );
        }
        write_ini(&ini_path, &system)?;
    }
    write_ini(&paths.user_ini, &user)?;
    if active_engine == "dxrust" {
        sync_dxrust_settings(settings, None);
    }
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
        assert!(!exe_supports_gui_scale(&stock));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn target_inis_includes_mod_and_documents_inis_when_present() {
        let dir = std::env::temp_dir().join(format!("deusexe-inis-{}", std::process::id()));
        let sys = dir.join("System");
        let docs = dir.join("Docs");
        std::fs::create_dir_all(&sys).unwrap();
        std::fs::create_dir_all(docs.join("Deus Ex/System")).unwrap();
        std::fs::write(sys.join("GMDX.ini"), b"").unwrap();
        std::fs::write(docs.join("Deus Ex/System/DeusEx.ini"), b"").unwrap();
        let paths = GamePaths::resolve(&sys, Some(&docs), &Options::default());
        let list = target_inis(&paths, &dir, "GMDX", "");
        assert_eq!(list.len(), 3);
        assert_eq!(list[0], sys.join("DeusEx.ini"));
        assert_eq!(list[1], sys.join("GMDX.ini"));
        assert_eq!(list[2], docs.join("Deus Ex/System/DeusEx.ini"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
