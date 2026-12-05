//! File redirection rules from `FFileManagerDeusExe`:
//! mod `.int` overrides and highest-priority `DeusExCon*.u` packages.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The `IntPaths` entries of `[DeusExe]`, in file order (highest first).
/// Each value is a glob such as `..\Shifter\*.int`; only the folder matters.
pub fn int_paths(ini: &crate::ini::Ini, section: &str) -> Vec<PathBuf> {
    ini.entries()
        .filter(|e| {
            e.section.eq_ignore_ascii_case(section) && e.key.eq_ignore_ascii_case("IntPaths")
        })
        .filter_map(|e| {
            let normalized = e.value.trim().replace('\\', "/");
            Path::new(&normalized).parent().map(Path::to_path_buf)
        })
        .filter(|p| !p.as_os_str().is_empty())
        .collect()
}

/// Resolves an open of a `.int`/localized file to the first matching override.
/// A localized name falls back to the plain `.int` copy.
pub fn int_override(old_name: &Path, paths: &[PathBuf], language: &str) -> Option<PathBuf> {
    let extension = old_name.extension()?.to_str()?;
    let is_int = extension.eq_ignore_ascii_case("int");
    let is_localized = !is_int && extension.eq_ignore_ascii_case(language);
    if !is_int && !is_localized {
        return None;
    }

    let file_name = old_name.file_name()?;
    for dir in paths {
        let candidate = dir.join(file_name);
        if candidate.is_file() {
            return Some(candidate);
        }
        if is_localized {
            let fallback = candidate.with_extension("int");
            if fallback.is_file() {
                return Some(fallback);
            }
        }
    }
    None
}

/// Scans `DeusExCon*.u` packages in priority order. Keys are lowercased file
/// names so the game's bare-name loads match regardless of case.
pub fn con_overrides(system_dir: &Path, search_dirs: &[PathBuf]) -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    let mut scanned: Vec<String> = Vec::new();

    for relative in search_dirs {
        let dir = if relative.is_absolute() {
            relative.clone()
        } else {
            system_dir.join(relative)
        };
        let key = dir.to_string_lossy().to_lowercase();
        if scanned.contains(&key) {
            continue;
        }
        scanned.push(key);

        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_lowercase();
            if lower.starts_with("deusexcon") && lower.ends_with(".u") && !map.contains_key(&lower)
            {
                map.insert(lower, path);
            }
        }
    }
    map
}

/// Only conversation packages are redirected.
pub fn con_override(map: &HashMap<String, PathBuf>, old_name: &Path) -> Option<PathBuf> {
    let name = old_name.file_name()?.to_str()?.to_lowercase();
    if !name.ends_with(".u") {
        return None;
    }
    map.get(&name).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("deusexe-fs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn int_paths_keep_priority_order() {
        let ini = crate::ini::Ini::parse(
            "[DeusExe]\nIntPaths=..\\A\\*.int\nIntPaths=..\\B\\*.int\nOther=..\\C\\*.int\n",
        );
        assert_eq!(
            int_paths(&ini, "DeusExe"),
            vec![PathBuf::from("../A"), PathBuf::from("../B")]
        );
    }

    #[test]
    fn int_override_prefers_first_existing_and_falls_back() {
        let root = temp("int");
        std::fs::create_dir_all(root.join("A")).unwrap();
        std::fs::create_dir_all(root.join("B")).unwrap();
        std::fs::write(root.join("B/Menu.int"), b"b").unwrap();
        std::fs::write(root.join("A/Menu.frt"), b"a").unwrap();
        let paths = vec![root.join("A"), root.join("B")];

        assert_eq!(
            int_override(Path::new("Menu.frt"), &paths, "frt"),
            Some(root.join("A/Menu.frt"))
        );
        assert_eq!(
            int_override(Path::new("Menu.int"), &paths, "frt"),
            Some(root.join("B/Menu.int"))
        );
        assert_eq!(int_override(Path::new("Menu.u"), &paths, "frt"), None);
    }

    #[test]
    fn localized_falls_back_to_plain_int() {
        let root = temp("intfallback");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("Menu.int"), b"x").unwrap();
        let paths = vec![root.clone()];
        assert_eq!(
            int_override(Path::new("Menu.frt"), &paths, "frt"),
            Some(root.join("Menu.int"))
        );
    }

    #[test]
    fn con_overrides_keep_the_first_copy_case_insensitively() {
        let system = temp("con");
        std::fs::create_dir_all(system.join("System")).unwrap();
        std::fs::create_dir_all(system.join("Mod")).unwrap();
        std::fs::write(system.join("System/DeusExConEntry.u"), b"origin").unwrap();
        std::fs::write(system.join("Mod/deusexconentry.u"), b"mod").unwrap();

        let map = con_overrides(&system, &[PathBuf::from("Mod"), PathBuf::from("System")]);
        assert_eq!(
            con_override(&map, Path::new("DeusExConEntry.u")),
            Some(system.join("Mod/deusexconentry.u"))
        );
        assert_eq!(con_override(&map, Path::new("Other.u")), None);
    }
}
