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
    mods.sort_by_key(|a| a.name.to_lowercase());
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
    remove_overlay_files(&root, name);
    Ok(resolved)
}

fn manifest_path(game_root: &Path, name: &str) -> PathBuf {
    game_root.join(format!(".overlay-{name}.txt"))
}

/// Lists the files an overlay mod added outside its own folder (paths relative to the game folder).
pub fn write_overlay_manifest(
    game_root: &Path,
    name: &str,
    files: &[PathBuf],
) -> Result<(), String> {
    let text: String = files
        .iter()
        .map(|f| format!("{}\n", f.to_string_lossy().replace('\\', "/")))
        .collect();
    std::fs::write(manifest_path(game_root, name), text).map_err(|e| e.to_string())
}

fn backup_dir(game_root: &Path, name: &str) -> PathBuf {
    game_root.join(format!(".overlay-{name}-backup"))
}

/// Copies the game's original versions of `files` (paths relative to the game folder; missing ones are skipped) so
/// removing the mod can put them back.
pub fn write_overlay_backup(game_root: &Path, name: &str, files: &[PathBuf]) -> Result<(), String> {
    let dir = backup_dir(game_root, name);
    for rel in files {
        let source = game_root.join(rel);
        if !source.is_file() {
            continue;
        }
        let dest = dir.join(rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::copy(&source, &dest).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn restore_backup(game_root: &Path, name: &str) {
    fn walk(dir: &Path, base: &Path, game_root: &Path) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, base, game_root);
            } else if let Ok(rel) = path.strip_prefix(base) {
                let _ = std::fs::copy(&path, game_root.join(rel));
            }
        }
    }
    let dir = backup_dir(game_root, name);
    walk(&dir, &dir, game_root);
    let _ = std::fs::remove_dir_all(dir);
}

/// Files the Nameless Mod's installer added before manifests existed: its own names only, never shared drivers.
fn legacy_overlay_file(name: &str, rel: &str) -> bool {
    if !name.eq_ignore_ascii_case("TNM2") {
        return false;
    }
    let lower = rel.to_ascii_lowercase();
    let file = lower.rsplit('/').next().unwrap_or("");
    (lower.starts_with("system/")
        && (file.starts_with("tnm")
            || file.starts_with("dxogg")
            || file.starts_with("boost_regex")))
        || (lower.starts_with("help/") && file.starts_with("tnm"))
        || matches!(
            lower.as_str(),
            "system/umenu.u"
                | "system/launch.int"
                | "system/manifest.int"
                | "system/deusex.opt"
                | "system/windrvext.dll"
                | "system/windrvlite.dll"
        )
}

/// Removes the files an overlay mod put outside its folder, so the base game boots again. Only files named in the
/// mod's own manifest (or, for old Nameless installs, its known names) are touched; a path that escapes the game
/// folder is ignored.
fn remove_overlay_files(game_root: &Path, name: &str) {
    restore_backup(game_root, name);
    let manifest = manifest_path(game_root, name);
    let mut listed: Vec<String> = match std::fs::read_to_string(&manifest) {
        Ok(text) => text.lines().map(str::to_owned).collect(),
        Err(_) => legacy_overlay_candidates(game_root, name),
    };
    // Files the mod wrote after install (TNM.ini, logs) are in no manifest; its own `tnm*` names are safe to sweep.
    listed.extend(
        legacy_overlay_candidates(game_root, name)
            .into_iter()
            .filter(|rel| {
                rel.rsplit('/')
                    .next()
                    .is_some_and(|f| f.to_ascii_lowercase().starts_with("tnm"))
            }),
    );
    for rel in listed {
        let path = Path::new(&rel);
        if rel.is_empty()
            || path.is_absolute()
            || path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            continue;
        }
        if std::fs::remove_file(game_root.join(path)).is_ok() {
            prune_empty_parents(game_root, path);
        }
    }
    let _ = std::fs::remove_file(manifest);
}

/// Removes folders the mod created that its removal left empty; `remove_dir` refuses non-empty ones, and base-game
/// folders are never touched.
fn prune_empty_parents(game_root: &Path, rel: &Path) {
    for dir in rel.ancestors().skip(1) {
        let Some(top) = dir.file_name().and_then(|n| n.to_str()) else {
            break;
        };
        if BASE_DIRS.iter().any(|b| b.eq_ignore_ascii_case(top)) && dir.components().count() == 1 {
            break;
        }
        if std::fs::remove_dir(game_root.join(dir)).is_err() {
            break;
        }
    }
}

fn legacy_overlay_candidates(game_root: &Path, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for dir in ["System", "Help"] {
        let Ok(entries) = std::fs::read_dir(game_root.join(dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            if !entry.path().is_file() {
                continue;
            }
            let rel = format!("{dir}/{}", entry.file_name().to_string_lossy());
            if legacy_overlay_file(name, &rel) {
                out.push(rel);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("deusexe-mods-{name}-{}", std::process::id()));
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
        for name in [
            "..", "../x", "a/b", r"a\b", "system", "Textures", ".hidden", "",
        ] {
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

    #[test]
    fn removing_an_overlay_mod_takes_out_only_what_it_added() {
        let root = temp("overlay-remove");
        std::fs::create_dir_all(root.join("System")).unwrap();
        std::fs::create_dir_all(root.join("TNM2")).unwrap();
        std::fs::write(root.join("System/Engine.dll"), b"base").unwrap();
        std::fs::write(root.join("System/TNM.u"), b"mod").unwrap();
        std::fs::write(root.join("System/UMenu.u"), b"mod").unwrap();
        write_overlay_manifest(
            &root,
            "TNM2",
            &[
                PathBuf::from("System/TNM.u"),
                PathBuf::from("System/UMenu.u"),
                PathBuf::from("../escape.txt"),
            ],
        )
        .unwrap();
        std::fs::write(root.parent().unwrap().join("escape.txt"), b"keep").unwrap();
        remove(&root, "TNM2").unwrap();
        assert!(root.join("System/Engine.dll").is_file());
        assert!(!root.join("System/TNM.u").exists());
        assert!(!root.join("System/UMenu.u").exists());
        assert!(!root.join(".overlay-TNM2.txt").exists());
        assert!(root.parent().unwrap().join("escape.txt").is_file());
        let _ = std::fs::remove_file(root.parent().unwrap().join("escape.txt"));
    }

    #[test]
    fn old_nameless_installs_without_a_manifest_are_cleaned_by_name() {
        let root = temp("overlay-legacy");
        std::fs::create_dir_all(root.join("System")).unwrap();
        std::fs::create_dir_all(root.join("TNM2")).unwrap();
        for f in ["Engine.dll", "D3D9Drv.dll", "TNM.u", "DXOgg.dll", "UMenu.u"] {
            std::fs::write(root.join("System").join(f), b"x").unwrap();
        }
        remove(&root, "TNM2").unwrap();
        assert!(root.join("System/Engine.dll").is_file());
        assert!(root.join("System/D3D9Drv.dll").is_file());
        assert!(!root.join("System/TNM.u").exists());
        assert!(!root.join("System/DXOgg.dll").exists());
        assert!(!root.join("System/UMenu.u").exists());
    }

    #[test]
    fn removing_an_overlay_mod_restores_the_originals_it_changed() {
        let root = temp("overlay-restore");
        std::fs::create_dir_all(root.join("System")).unwrap();
        std::fs::create_dir_all(root.join("TNM2")).unwrap();
        std::fs::write(root.join("System/DeusEx.ini"), b"original").unwrap();
        std::fs::write(root.join("System/Engine.u"), b"original").unwrap();
        write_overlay_backup(
            &root,
            "TNM2",
            &[
                PathBuf::from("System/DeusEx.ini"),
                PathBuf::from("System/Engine.u"),
            ],
        )
        .unwrap();
        std::fs::write(root.join("System/DeusEx.ini"), b"modded").unwrap();
        std::fs::write(root.join("System/Engine.u"), b"modded").unwrap();
        remove(&root, "TNM2").unwrap();
        assert_eq!(
            std::fs::read(root.join("System/DeusEx.ini")).unwrap(),
            b"original"
        );
        assert_eq!(
            std::fs::read(root.join("System/Engine.u")).unwrap(),
            b"original"
        );
        assert!(!root.join(".overlay-TNM2-backup").exists());
    }

    #[test]
    fn overlay_removal_sweeps_generated_tnm_files_and_empty_folders() {
        let root = temp("overlay-generated");
        std::fs::create_dir_all(root.join("System/TNMLibs")).unwrap();
        std::fs::create_dir_all(root.join("TNM2")).unwrap();
        std::fs::write(root.join("System/Engine.dll"), b"base").unwrap();
        std::fs::write(root.join("System/TNMLibs/a.dll"), b"mod").unwrap();
        std::fs::write(root.join("System/TNMUser.ini"), b"generated").unwrap();
        write_overlay_manifest(&root, "TNM2", &[PathBuf::from("System/TNMLibs/a.dll")]).unwrap();
        remove(&root, "TNM2").unwrap();
        assert!(root.join("System/Engine.dll").is_file());
        assert!(!root.join("System/TNMUser.ini").exists());
        assert!(!root.join("System/TNMLibs").exists());
        assert!(root.join("System").is_dir());
    }
}
