//! Port of `FFileManagerDeusExeDataDir::ToModernFileName`.
//!
//! Game files stay in the install; configuration and saves are redirected to
//! the Documents data directory (or the `-gamename` folder). Reads fall back
//! to the install copy when no redirected file exists.

use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
    Directory,
}

#[derive(Clone, Debug)]
pub struct DataDirMapping {
    system_dir: PathBuf,
    game_root: PathBuf,
    data_dir: PathBuf,
}

impl DataDirMapping {
    pub fn new(system_dir: &Path, data_dir: &Path) -> Self {
        let system_dir = normalize(system_dir);
        let game_root = system_dir
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| system_dir.clone());
        Self {
            system_dir,
            game_root,
            data_dir: normalize(data_dir),
        }
    }

    /// Returns the redirected path, or `None` to use the requested one.
    pub fn resolve(&self, requested: &Path, access: Access) -> Option<PathBuf> {
        let relative = if requested.is_absolute() {
            let requested = normalize(requested);
            if requested.starts_with(&self.data_dir) {
                return None;
            }
            if !requested.starts_with(&self.game_root) {
                return None;
            }
            relative_from(&self.system_dir, &requested)?
        } else {
            requested.to_path_buf()
        };

        let candidate = normalize(&self.data_dir.join("System").join(relative));
        let original = if requested.is_absolute() {
            requested.to_path_buf()
        } else {
            self.system_dir.join(requested)
        };
        if access != Access::Write && !candidate.exists() && original.exists() {
            return None;
        }
        Some(candidate)
    }

    /// Parent directories a write must create before opening the file.
    pub fn ensure_parent(path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(())
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// Lexical `path` relative to `base`; both must be absolute and normalized.
fn relative_from(base: &Path, path: &Path) -> Option<PathBuf> {
    let base: Vec<_> = base.components().collect();
    let path: Vec<_> = path.components().collect();
    if base.is_empty() || path.is_empty() || base[0] != path[0] {
        return None;
    }
    let common = base.iter().zip(&path).take_while(|(a, b)| a == b).count();
    let mut out = PathBuf::new();
    for _ in common..base.len() {
        out.push("..");
    }
    for component in &path[common..] {
        out.push(component);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("deusexe-datadir-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fixture(name: &str) -> (PathBuf, PathBuf, DataDirMapping) {
        let root = temp(name);
        let game = root.join("game");
        let system = game.join("System");
        let documents = root.join("docs/Deus Ex");
        std::fs::create_dir_all(&system).unwrap();
        std::fs::create_dir_all(documents.join("System")).unwrap();
        std::fs::write(system.join("DeusEx.ini"), b"install").unwrap();
        std::fs::write(system.join("User.ini"), b"install").unwrap();
        std::fs::write(documents.join("System/User.ini"), b"data").unwrap();
        let mapping = DataDirMapping::new(&system, &documents);
        (game, documents, mapping)
    }

    #[test]
    fn redirects_config_when_the_data_copy_exists() {
        let (_game, documents, mapping) = fixture("redirect");
        assert_eq!(
            mapping.resolve(Path::new("User.ini"), Access::Read),
            Some(documents.join("System/User.ini"))
        );
    }

    #[test]
    fn reads_fall_back_to_the_install_copy() {
        let (_game, _documents, mapping) = fixture("fallback");
        assert_eq!(mapping.resolve(Path::new("DeusEx.ini"), Access::Read), None);
    }

    #[test]
    fn writes_always_redirect() {
        let (_game, documents, mapping) = fixture("redirect");
        assert_eq!(
            mapping.resolve(Path::new("Save/1.sav"), Access::Write),
            Some(documents.join("System/Save/1.sav"))
        );
    }

    #[test]
    fn absolute_install_paths_are_rebased() {
        let (game, documents, mapping) = fixture("absolute");
        let requested = game.join("System/User.ini");
        assert_eq!(
            mapping.resolve(&requested, Access::Read),
            Some(documents.join("System/User.ini"))
        );
        std::fs::create_dir_all(game.join("Maps")).unwrap();
        std::fs::write(game.join("Maps/A.dx"), b"map").unwrap();
        assert_eq!(mapping.resolve(&game.join("Maps/A.dx"), Access::Read), None);
        assert_eq!(
            mapping.resolve(&game.join("Maps/A.dx"), Access::Write),
            Some(documents.join("Maps/A.dx"))
        );
        assert_eq!(
            mapping.resolve(Path::new("/elsewhere/User.ini"), Access::Write),
            None
        );
    }

    #[test]
    fn already_redirected_paths_are_not_mapped_twice() {
        let (_game, documents, mapping) = fixture("redirect");
        let requested = documents.join("System/User.ini");
        assert_eq!(mapping.resolve(&requested, Access::Write), None);
    }
}
