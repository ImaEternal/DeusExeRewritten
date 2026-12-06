//! Windows scales programs that do not declare DPI awareness, which is what
//! pushes Deus Ex's window past the screen edge at high resolutions. The
//! compatibility flag below turns that scaling off for the game's exe only.

use std::path::Path;

#[cfg_attr(not(windows), allow(dead_code))]
const FLAG: &str = "HIGHDPIAWARE";

/// Adds or removes the flag in a compatibility-layer value such as `~ WIN98 HIGHDPIAWARE`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn merge_flags(existing: &str, on: bool) -> Option<String> {
    let mut flags: Vec<&str> = existing
        .split_whitespace()
        .filter(|f| *f != "~" && !f.eq_ignore_ascii_case(FLAG))
        .collect();
    if on {
        flags.push(FLAG);
    }
    (!flags.is_empty()).then(|| format!("~ {}", flags.join(" ")))
}

#[cfg(windows)]
pub(crate) fn set_dpi_aware(exe: &Path, on: bool) -> Result<(), String> {
    use std::process::Command;
    const KEY: &str = r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
    let name = exe.display().to_string();
    let existing = deusexe_modkit::download::quiet(&mut Command::new("reg"))
        .args(["query", KEY, "/v", &name])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            let text = String::from_utf8_lossy(&o.stdout).into_owned();
            text.lines()
                .find_map(|l| l.split("REG_SZ").nth(1))
                .unwrap_or("")
                .trim()
                .to_owned()
        })
        .unwrap_or_default();
    let ok = match merge_flags(&existing, on) {
        Some(value) => deusexe_modkit::download::quiet(&mut Command::new("reg"))
            .args(["add", KEY, "/v", &name, "/t", "REG_SZ", "/d", &value, "/f"])
            .output(),
        None => deusexe_modkit::download::quiet(&mut Command::new("reg"))
            .args(["delete", KEY, "/v", &name, "/f"])
            .output(),
    };
    match ok {
        Ok(out) if out.status.success() => Ok(()),
        Ok(_) if existing.is_empty() && !on => Ok(()),
        Ok(out) => Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(not(windows))]
pub(crate) fn set_dpi_aware(_exe: &Path, _on: bool) -> Result<(), String> {
    Ok(())
}

/// What is wrong with a resolution choice for the chosen window mode.
pub(crate) fn resolution_warning(
    mode_fullscreen: bool,
    mode_borderless: bool,
    mode_windowed: bool,
    res: (u32, u32),
    desktop: (u32, u32),
    modes: &[(u32, u32)],
) -> Option<&'static str> {
    if mode_windowed && res.1 + 80 > desktop.1 {
        Some(
            "A window with its title bar is taller than the screen; use Borderless or a smaller size.",
        )
    } else if res.0 > desktop.0 || res.1 > desktop.1 {
        Some("Larger than your screen, so the picture runs off the edges.")
    } else if mode_fullscreen && !modes.contains(&res) {
        Some("Your display has no mode this size, so fullscreen may not start.")
    } else if mode_borderless
        && u64::from(res.0) * u64::from(desktop.1) != u64::from(res.1) * u64::from(desktop.0)
    {
        Some("A different shape from your screen, so the picture is stretched.")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_is_added_and_removed_without_touching_others() {
        assert_eq!(merge_flags("", true).as_deref(), Some("~ HIGHDPIAWARE"));
        assert_eq!(
            merge_flags("~ WIN98", true).as_deref(),
            Some("~ WIN98 HIGHDPIAWARE")
        );
        assert_eq!(
            merge_flags("~ WIN98 HIGHDPIAWARE", false).as_deref(),
            Some("~ WIN98")
        );
        assert_eq!(merge_flags("~ HIGHDPIAWARE", false), None);
    }

    #[test]
    fn resolution_problems_are_named() {
        let desk = (1920, 1080);
        let modes = [(1280, 720), (1920, 1080)];
        assert!(
            resolution_warning(false, true, false, (2560, 1440), desk, &modes)
                .unwrap()
                .contains("Larger")
        );
        assert!(
            resolution_warning(true, false, false, (1600, 900), desk, &modes)
                .unwrap()
                .contains("no mode")
        );
        assert!(
            resolution_warning(false, true, false, (1024, 768), desk, &modes)
                .unwrap()
                .contains("shape")
        );
        assert!(resolution_warning(false, true, false, (1280, 720), desk, &modes).is_none());
        assert!(resolution_warning(true, false, false, (1920, 1080), desk, &modes).is_none());
        assert!(
            resolution_warning(false, false, true, (1920, 1080), desk, &modes)
                .unwrap()
                .contains("title bar")
        );
        assert!(resolution_warning(false, false, true, (1280, 720), desk, &modes).is_none());
    }
}
