//! Game engines the launcher installs. Each engine has a record folder
//! `<root>/<id>/` with an `engine.txt` (release tag, executable, and whether
//! the files live in the game's System folder). Engines that must sit beside
//! the game's own files are placed in `System` through the reversible patch
//! mechanism, so every file they replace is backed up and uninstall restores
//! the game exactly as it was.

use crate::{github, patch};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub tag: String,
    /// Folder the engine's files are in.
    pub dir: PathBuf,
    pub exe: PathBuf,
    /// The engine's own files (relative to `dir`) when it shares a folder with
    /// the game; `None` when it has a folder to itself.
    pub files: Option<Vec<String>>,
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn find_exe(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_file()
            && entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(name)
        {
            return Some(path);
        }
    }
    if depth == 0 {
        return None;
    }
    for entry in fs::read_dir(dir).ok()?.flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir())
            && let Some(found) = find_exe(&entry.path(), name, depth - 1)
        {
            return Some(found);
        }
    }
    None
}

fn backup_dir(root: &Path, id: &str) -> PathBuf {
    root.join(id).join("backup")
}

/// The installed engine `id`. `system` is the game's System folder, needed to
/// find engines that were installed into it.
pub fn installed(root: &Path, id: &str, system: Option<&Path>) -> Option<Installed> {
    if !valid_id(id) {
        return None;
    }
    let dir = root.join(id);
    let text = fs::read_to_string(dir.join("engine.txt")).ok()?;
    let mut lines = text.lines();
    let tag = lines.next()?.to_owned();
    let relative = PathBuf::from(lines.next()?);
    if relative
        .components()
        .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return None;
    }
    if lines.next() == Some("system") {
        let system = system?;
        let exe = system.join(relative);
        let files = patch::Manifest::read(&backup_dir(root, id))
            .map(|m| m.created.into_iter().chain(m.replaced).collect());
        return exe.is_file().then_some(Installed {
            tag,
            dir: system.to_path_buf(),
            exe,
            files,
        });
    }
    let exe = dir.join(relative);
    exe.is_file().then_some(Installed {
        tag,
        dir,
        exe,
        files: None,
    })
}

/// Unpacks `archive` as engine `id`. With `system`, the engine's files go into
/// that folder (backed up and reversible); otherwise into `<root>/<id>/`,
/// built beside the old copy and swapped in last.
pub fn install_from_archive(
    root: &Path,
    id: &str,
    archive: &Path,
    tag: &str,
    exe_name: &str,
    system: Option<&Path>,
) -> Result<Installed, String> {
    if !valid_id(id) || tag.contains('\n') || exe_name.contains(['/', '\\']) {
        return Err("invalid engine description".into());
    }
    fs::create_dir_all(root).map_err(|e| format!("cannot create the engines folder: {e}"))?;
    let fresh = root.join(format!("{id}.new"));
    let _ = fs::remove_dir_all(&fresh);
    crate::download::extract_archive(archive, &fresh).inspect_err(|_| {
        let _ = fs::remove_dir_all(&fresh);
    })?;
    let Some(exe) = find_exe(&fresh, exe_name, 3) else {
        let _ = fs::remove_dir_all(&fresh);
        return Err(format!("the download does not contain {exe_name}"));
    };
    let live = root.join(id);
    if let Some(system) = system {
        // Whatever was there before goes back first, so the new backup holds
        // the game's own files and never a previous engine's.
        uninstall(root, id, Some(system))?;
        let content = exe.parent().unwrap_or(&fresh).to_path_buf();
        fs::create_dir_all(&live).map_err(|e| e.to_string())?;
        let placed = patch::install_dir(&content, system, &backup_dir(root, id), tag);
        let _ = fs::remove_dir_all(&fresh);
        if let Err(error) = placed {
            let _ = fs::remove_dir_all(&live);
            return Err(error);
        }
        fs::write(
            live.join("engine.txt"),
            format!("{tag}\n{exe_name}\nsystem\n"),
        )
        .map_err(|e| e.to_string())?;
        return installed(root, id, Some(system))
            .ok_or_else(|| "the engine was installed but cannot be found".into());
    }
    let relative = exe
        .strip_prefix(&fresh)
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .replace('\\', "/");
    fs::write(fresh.join("engine.txt"), format!("{tag}\n{relative}\n"))
        .map_err(|e| e.to_string())?;
    let old = root.join(format!("{id}.old"));
    let _ = fs::remove_dir_all(&old);
    if live.exists() {
        fs::rename(&live, &old).map_err(|e| format!("cannot replace the installed engine: {e}"))?;
    }
    if let Err(error) = fs::rename(&fresh, &live) {
        if old.exists() {
            let _ = fs::rename(&old, &live);
        }
        let _ = fs::remove_dir_all(&fresh);
        return Err(format!("cannot finish the install: {error}"));
    }
    let _ = fs::remove_dir_all(&old);
    installed(root, id, None).ok_or_else(|| "the engine was unpacked but cannot be found".into())
}

/// Downloads the newest release of `repo` and installs it as `id`.
#[allow(clippy::too_many_arguments)]
pub fn install_latest(
    root: &Path,
    id: &str,
    repo: &str,
    allow_prerelease: bool,
    asset_ok: &dyn Fn(&str) -> bool,
    exe_name: &str,
    system: Option<&Path>,
    progress: impl FnMut(u64, u64),
) -> Result<Installed, String> {
    let (release, asset) = github::latest_with_asset(repo, allow_prerelease, asset_ok)?;
    if !github::trusted_url(&asset.url) {
        return Err("the download is not hosted on GitHub; refusing it".into());
    }
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let file = root.join(format!(
        "{id}.download.{}",
        asset.name.rsplit('.').next().unwrap_or("zip")
    ));
    let result =
        crate::download::download_with_progress(&asset.url, &file, progress).and_then(|_| {
            let size = fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
            if asset.size != 0 && size != asset.size {
                return Err(format!(
                    "download is incomplete ({size} of {} bytes)",
                    asset.size
                ));
            }
            install_from_archive(root, id, &file, &release.tag, exe_name, system)
        });
    let _ = fs::remove_file(&file);
    result
}

/// Removes engine `id`. A System install is undone file by file first.
pub fn uninstall(root: &Path, id: &str, system: Option<&Path>) -> Result<(), String> {
    if !valid_id(id) {
        return Err("invalid engine name".into());
    }
    let dir = root.join(id);
    if !dir.exists() {
        return Ok(());
    }
    let backup = backup_dir(root, id);
    if backup.exists() {
        let system = system.ok_or("the game folder is not set; cannot undo the engine's files")?;
        patch::uninstall(system, &backup)?;
    }
    fs::remove_dir_all(&dir).map_err(|e| format!("cannot remove the engine (is it running?): {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_with(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name, data) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("deusexe-engine-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn installs_finds_the_exe_in_a_subfolder_and_uninstalls() {
        let root = scratch("flow");
        let zip = root.join("e.zip");
        zip_with(&zip, &[("Engine/Eng.exe", b"x"), ("Engine/data.pk3", b"d")]);
        let engines = root.join("engines");
        let got = install_from_archive(&engines, "dxengine", &zip, "v1", "eng.exe", None).unwrap();
        assert_eq!(got.tag, "v1");
        assert!(got.exe.ends_with("Engine/Eng.exe"));
        assert_eq!(installed(&engines, "dxengine", None), Some(got));
        uninstall(&engines, "dxengine", None).unwrap();
        assert!(installed(&engines, "dxengine", None).is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_update_replaces_and_a_bad_archive_keeps_the_old_install() {
        let root = scratch("update");
        let engines = root.join("engines");
        let v1 = root.join("v1.zip");
        zip_with(&v1, &[("e.exe", b"1")]);
        install_from_archive(&engines, "x", &v1, "v1", "e.exe", None).unwrap();
        let v2 = root.join("v2.zip");
        zip_with(&v2, &[("e.exe", b"2")]);
        assert_eq!(
            install_from_archive(&engines, "x", &v2, "v2", "e.exe", None)
                .unwrap()
                .tag,
            "v2"
        );
        let bad = root.join("bad.zip");
        zip_with(&bad, &[("readme.txt", b"no exe")]);
        assert!(install_from_archive(&engines, "x", &bad, "v3", "e.exe", None).is_err());
        assert_eq!(installed(&engines, "x", None).unwrap().tag, "v2");
        assert!(!engines.join("x.new").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn ids_cannot_escape_the_engines_folder() {
        assert!(!valid_id("../x") && !valid_id("a/b") && !valid_id(""));
        assert!(installed(Path::new("/nonexistent"), "../x", None).is_none());
        assert!(uninstall(Path::new("/tmp"), "..", None).is_err());
    }

    #[test]
    fn a_system_install_backs_up_and_uninstall_restores_the_game() {
        let root = scratch("system");
        let system = root.join("System");
        fs::create_dir_all(&system).unwrap();
        fs::write(system.join("OpenAL32.dll"), b"game's own 32-bit copy").unwrap();
        fs::write(system.join("DeusEx.exe"), b"game").unwrap();
        let zip = root.join("e.zip");
        zip_with(
            &zip,
            &[
                ("DXEngine/DXEngine.exe", b"engine"),
                ("DXEngine/OpenAL32.dll", b"64-bit"),
                ("DXEngine/DXEngine.pk3", b"pk3"),
            ],
        );
        let engines = root.join("engines");
        let got = install_from_archive(
            &engines,
            "dxengine",
            &zip,
            "v1",
            "DXEngine.exe",
            Some(&system),
        )
        .unwrap();
        assert_eq!(got.exe, system.join("DXEngine.exe"));
        assert_eq!(fs::read(system.join("OpenAL32.dll")).unwrap(), b"64-bit");
        assert_eq!(
            installed(&engines, "dxengine", Some(&system)),
            Some(got.clone())
        );
        assert!(got.files.unwrap().iter().any(|f| f == "OpenAL32.dll"));
        // Updating keeps the backup of the game's file, not the old engine's.
        install_from_archive(
            &engines,
            "dxengine",
            &zip,
            "v2",
            "DXEngine.exe",
            Some(&system),
        )
        .unwrap();
        uninstall(&engines, "dxengine", Some(&system)).unwrap();
        assert_eq!(
            fs::read(system.join("OpenAL32.dll")).unwrap(),
            b"game's own 32-bit copy"
        );
        assert!(!system.join("DXEngine.exe").exists() && !system.join("DXEngine.pk3").exists());
        assert_eq!(fs::read(system.join("DeusEx.exe")).unwrap(), b"game");
        assert!(!engines.join("dxengine").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
