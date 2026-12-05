//! Installed mod discovery and safe removal.

use std::path::{Path, PathBuf};

/// Directories that belong to the base game and are never mods.
pub const BASE_DIRS: [&str; 9] = [
    "system", "textures", "maps", "music", "sounds", "save", "help", "web", "logs",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledMod {
    pub name: String,
    pub path: PathBuf,
}

impl InstalledMod {
    pub fn system_dir(&self) -> PathBuf {
        self.path.join("System")
    }
}

/// A mod is a directory next to the game that carries its own `System`
/// folder with Unreal packages or config overrides.
pub fn scan(game_root: &Path) -> Vec<InstalledMod> {
    let mut mods: Vec<InstalledMod> = std::fs::read_dir(game_root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_str()?.to_owned();
            is_mod_dir(&path).then_some(InstalledMod { name, path })
        })
        .collect();
    mods.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    mods
}

pub fn is_mod_dir(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if !valid_mod_name(name) {
        return false;
    }
    let system = path.join("System");
    let Ok(entries) = std::fs::read_dir(system) else {
        return false;
    };
    entries.flatten().any(|entry| {
        entry
            .path()
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| {
                e.eq_ignore_ascii_case("u")
                    || e.eq_ignore_ascii_case("int")
                    || e.eq_ignore_ascii_case("ini")
            })
    })
}

/// Mod names become folders, so separators, traversal and base-game names are
/// rejected before anything touches the filesystem.
pub fn valid_mod_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." || name.starts_with('.') {
        return false;
    }
    if name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        return false;
    }
    if BASE_DIRS.iter().any(|base| base.eq_ignore_ascii_case(name)) {
        return false;
    }
    true
}

/// Deletes a mod folder, refusing anything that resolves outside the game
/// root or names a base-game directory.
pub fn remove(game_root: &Path, name: &str) -> Result<PathBuf, String> {
    if !valid_mod_name(name) {
        return Err(format!("'{name}' is not a valid mod name"));
    }
    let root = game_root
        .canonicalize()
        .map_err(|e| format!("game folder is not accessible: {e}"))?;
    let target = game_root.join(name);
    let resolved = target
        .canonicalize()
        .map_err(|e| format!("'{name}' is not installed: {e}"))?;
    if resolved.parent() != Some(root.as_path()) {
        return Err(format!("'{name}' is outside the game folder"));
    }
    if !resolved.is_dir() {
        return Err(format!("'{name}' is not a folder"));
    }
    std::fs::remove_dir_all(&resolved).map_err(|e| format!("could not remove '{name}': {e}"))?;
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "deusexe-mods-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_mod(root: &Path, name: &str) {
        let system = root.join(name).join("System");
        std::fs::create_dir_all(&system).unwrap();
        std::fs::write(system.join("Mod.u"), b"package").unwrap();
    }

    #[test]
    fn finds_mods_and_skips_base_directories() {
        let root = temp("scan");
        make_mod(&root, "GMDX");
        make_mod(&root, "Revision");
        std::fs::create_dir_all(root.join("Textures")).unwrap();
        std::fs::write(root.join("Textures/Tex.utx"), b"x").unwrap();
        std::fs::create_dir_all(root.join("Empty/System")).unwrap();

        let found: Vec<String> = scan(&root).into_iter().map(|m| m.name).collect();
        assert_eq!(found, vec!["GMDX", "Revision"]);
    }

    #[test]
    fn rejects_traversal_and_base_names() {
        for name in ["..", "../x", "a/b", r"a\b", "system", "Textures", ".hidden", ""] {
            assert!(!valid_mod_name(name), "{name}");
        }
        assert!(valid_mod_name("GMDX v10"));
    }

    #[test]
    fn removal_is_confined_to_the_game_root() {
        let root = temp("remove");
        make_mod(&root, "GMDX");
        let removed = remove(&root, "GMDX").unwrap();
        assert!(!removed.exists());
        assert!(remove(&root, "GMDX").is_err());

        std::fs::create_dir_all(root.join("System")).unwrap();
        assert!(remove(&root, "System").is_err());
        assert!(remove(&root, "..").is_err());
    }
}
