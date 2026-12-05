//! Game data-directory discovery and `[Core.System] Paths` rewriting.
//!
//! Mirrors `CDataDirDialog`: directories under the game root that contain
//! Unreal packages are offered as relative entries such as `..\Mod\*.u`.
//! `.int` overrides go to `[DeusExe] IntPaths` instead.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::ini::Ini;

pub const SUPPORTED_EXTENSIONS: [&str; 7] = ["int", "u", "utx", "umx", "dx", "unr", "uax"];
const MAX_DEPTH: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Candidate {
    /// Relative to the System directory, using Windows separators.
    pub dir: String,
    pub entries: Vec<String>,
}

pub fn scan(game_root: &Path) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    let mut visited = BTreeSet::new();
    walk(game_root, game_root, 0, &mut visited, &mut candidates);
    candidates.sort_by(|a, b| a.dir.to_lowercase().cmp(&b.dir.to_lowercase()));
    candidates
}

fn walk(
    game_root: &Path,
    dir: &Path,
    depth: usize,
    visited: &mut BTreeSet<PathBuf>,
    out: &mut Vec<Candidate>,
) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(canonical) = dir.canonicalize() else {
        return;
    };
    if !visited.insert(canonical) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    let mut extensions = BTreeSet::new();
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            subdirs.push(entry.path());
        } else if file_type.is_file() {
            if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                let ext = ext.to_ascii_lowercase();
                if SUPPORTED_EXTENSIONS.contains(&ext.as_str()) {
                    extensions.insert(ext);
                }
            }
        }
    }

    if !extensions.is_empty() && dir != game_root {
        let relative = dir
            .strip_prefix(game_root)
            .unwrap_or(dir)
            .to_string_lossy()
            .replace('/', "\\");
        let prefix = format!("..\\{relative}");
        out.push(Candidate {
            dir: prefix.clone(),
            entries: extensions
                .into_iter()
                .map(|ext| format!("{prefix}\\*.{ext}"))
                .collect(),
        });
    }

    for subdir in subdirs {
        walk(game_root, &subdir, depth + 1, visited, out);
    }
}

pub fn default_paths(default_ini: &Ini) -> Vec<String> {
    values(default_ini, "Core.System", "Paths")
}

pub fn current_paths(system_ini: &Ini) -> Vec<String> {
    values(system_ini, "Core.System", "Paths")
}

pub fn current_int_paths(system_ini: &Ini) -> Vec<String> {
    values(system_ini, "DeusExe", "IntPaths")
}

pub fn values(ini: &Ini, section: &str, key: &str) -> Vec<String> {
    ini.entries()
        .filter(|e| e.section.eq_ignore_ascii_case(section) && e.key.eq_ignore_ascii_case(key))
        .map(|e| e.value.to_owned())
        .collect()
}

/// Rebuilds both lists: defaults first, then the checked entries, with `.int`
/// entries kept in their own section. Duplicates are dropped.
pub fn apply(system_ini: &mut Ini, defaults: &[String], checked: &[String]) {
    let mut paths = defaults.to_vec();
    let mut ints = Vec::new();
    for entry in checked {
        if is_int_entry(entry) {
            push_unique(&mut ints, entry);
        } else {
            push_unique(&mut paths, entry);
        }
    }
    system_ini.set_all("Core.System", "Paths", &paths);
    system_ini.set_all("DeusExe", "IntPaths", &ints);
}

pub fn is_int_entry(entry: &str) -> bool {
    entry.to_ascii_lowercase().ends_with(".int")
}

fn push_unique(list: &mut Vec<String>, value: &str) {
    if !list.iter().any(|v| v.eq_ignore_ascii_case(value)) {
        list.push(value.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("deusexe-datadirs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn scans_package_directories_relative_to_system() {
        let root = temp("scan");
        std::fs::create_dir_all(root.join("System")).unwrap();
        std::fs::create_dir_all(root.join("Mod/System")).unwrap();
        std::fs::create_dir_all(root.join("Mod/Textures")).unwrap();
        std::fs::write(root.join("Mod/System/Mod.u"), b"x").unwrap();
        std::fs::write(root.join("Mod/System/Mod.int"), b"x").unwrap();
        std::fs::write(root.join("Mod/Textures/Mod.utx"), b"x").unwrap();
        std::fs::create_dir_all(root.join("Empty")).unwrap();

        let candidates = scan(&root);
        assert_eq!(
            candidates,
            vec![
                Candidate {
                    dir: "..\\Mod\\System".into(),
                    entries: vec![
                        "..\\Mod\\System\\*.int".into(),
                        "..\\Mod\\System\\*.u".into()
                    ],
                },
                Candidate {
                    dir: "..\\Mod\\Textures".into(),
                    entries: vec!["..\\Mod\\Textures\\*.utx".into()],
                },
            ]
        );
    }

    #[test]
    fn apply_keeps_defaults_and_splits_int_overrides() {
        let mut ini = Ini::parse(
            "[Core.System]\nPaths=..\\System\\*.u\nPaths=..\\Maps\\*.dx\n\n[DeusExe]\nIntPaths=..\\Old\\*.int\n",
        );
        apply(
            &mut ini,
            &["..\\System\\*.u".into(), "..\\Maps\\*.dx".into()],
            &[
                "..\\Mod\\System\\*.int".into(),
                "..\\Mod\\System\\*.u".into(),
                "..\\Mod\\Textures\\*.utx".into(),
            ],
        );
        assert_eq!(
            values(&ini, "Core.System", "Paths"),
            vec![
                "..\\System\\*.u",
                "..\\Maps\\*.dx",
                "..\\Mod\\System\\*.u",
                "..\\Mod\\Textures\\*.utx",
            ]
        );
        assert_eq!(
            values(&ini, "DeusExe", "IntPaths"),
            vec!["..\\Mod\\System\\*.int"]
        );
    }

    #[test]
    fn scan_ignores_unsupported_files() {
        let root = temp("unsupported");
        std::fs::create_dir_all(root.join("Docs")).unwrap();
        std::fs::write(root.join("Docs/readme.txt"), b"x").unwrap();
        assert!(scan(&root).is_empty());
    }
}
