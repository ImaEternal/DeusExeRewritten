//! Installs a patch archive into a game folder in a way that can be undone:
//! every file it replaces is copied aside first, and a manifest records what
//! was added and what was replaced.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 20_000;
const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub tag: String,
    /// Files the patch added (removed on uninstall).
    pub created: Vec<String>,
    /// Files the patch replaced (restored on uninstall).
    pub replaced: Vec<String>,
}

fn manifest_path(backup: &Path) -> PathBuf {
    backup.join("manifest.txt")
}

impl Manifest {
    fn write(&self, backup: &Path) -> Result<(), String> {
        let mut text = format!("tag {}\n", self.tag);
        for path in &self.created {
            text.push_str(&format!("C {path}\n"));
        }
        for path in &self.replaced {
            text.push_str(&format!("R {path}\n"));
        }
        fs::write(manifest_path(backup), text).map_err(|e| format!("cannot record the patch: {e}"))
    }

    pub fn read(backup: &Path) -> Option<Manifest> {
        let text = fs::read_to_string(manifest_path(backup)).ok()?;
        let mut manifest = Manifest::default();
        for line in text.lines() {
            if let Some(tag) = line.strip_prefix("tag ") {
                manifest.tag = tag.to_owned();
            } else if let Some(path) = line.strip_prefix("C ") {
                manifest.created.push(path.to_owned());
            } else if let Some(path) = line.strip_prefix("R ") {
                manifest.replaced.push(path.to_owned());
            }
        }
        Some(manifest)
    }
}

/// Downloads the newest release asset `asset_ok` accepts and installs it.
pub fn install_release(
    repo: &str,
    allow_prerelease: bool,
    asset_ok: &dyn Fn(&str) -> bool,
    dest: &Path,
    backup: &Path,
    progress: impl FnMut(u64, u64),
) -> Result<Manifest, String> {
    let (release, asset) = crate::github::latest_with_asset(repo, allow_prerelease, asset_ok)?;
    if !crate::github::trusted_url(&asset.url) {
        return Err("the download is not hosted on GitHub; refusing it".into());
    }
    if !asset.name.to_ascii_lowercase().ends_with(".zip") {
        return Err("this patch is not a zip; install it by hand".into());
    }
    let file = std::env::temp_dir().join(format!("deusexe-patch-{}.zip", std::process::id()));
    let result =
        crate::download::download_with_progress(&asset.url, &file, progress).and_then(|_| {
            let size = fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
            if asset.size != 0 && size != asset.size {
                return Err(format!(
                    "download is incomplete ({size} of {} bytes)",
                    asset.size
                ));
            }
            install_zip(&file, dest, backup, &release.tag)
        });
    let _ = fs::remove_file(&file);
    result
}

/// Installs the `prefix/` folder of a fixed archive (zip or 7z) at `url`,
/// which must match `sha256`, for patches that are not on GitHub releases.
/// The checksum is what makes plain http acceptable.
pub fn install_url_archive(
    url: &str,
    sha256: &str,
    prefix: &str,
    dest: &Path,
    backup: &Path,
    tag: &str,
    progress: impl FnMut(u64, u64),
) -> Result<Manifest, String> {
    if sha256.trim_start_matches("content:").len() != 64 {
        return Err("a download without a known checksum is refused".into());
    }
    let seven = url
        .split(['?', '#'])
        .next()
        .is_some_and(|u| u.to_ascii_lowercase().ends_with(".7z"));
    let file = std::env::temp_dir().join(format!(
        "deusexe-patch-{}.{}",
        std::process::id(),
        if seven { "7z" } else { "zip" }
    ));
    let unpacked = std::env::temp_dir().join(format!("deusexe-patch-{}-files", std::process::id()));
    let result = crate::download::download_with_progress(url, &file, progress).and_then(|_| {
        if !crate::tool::matches_pin(&file, sha256)? {
            return Err("the download does not match its known checksum; refusing it".into());
        }
        if seven {
            crate::download::extract_archive(&file, &unpacked)?;
            let src = if prefix.is_empty() {
                unpacked.clone()
            } else {
                unpacked.join(prefix)
            };
            install_dir(&src, dest, backup, tag)
        } else {
            install_zip_from(&file, prefix, dest, backup, tag)
        }
    });
    let _ = fs::remove_file(&file);
    let _ = fs::remove_dir_all(&unpacked);
    result
}

/// The name of another installed patch (a sibling backup folder) whose
/// manifest lists `key`, if any.
fn owned_by_other_patch(backup: &Path, key: &str) -> Option<String> {
    let root = backup.parent()?;
    fs::read_dir(root).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        if path == backup {
            return None;
        }
        let manifest = Manifest::read(&path)?;
        manifest
            .created
            .iter()
            .chain(&manifest.replaced)
            .any(|k| k == key)
            .then(|| entry.file_name().to_string_lossy().into_owned())
    })
}

/// Notes what is about to be written at `relative` under `dest`: copies the
/// file it will replace into `backup/files`, records it in `manifest`, and
/// returns the path to write.
fn prepare(
    dest: &Path,
    backup: &Path,
    relative: &Path,
    manifest: &mut Manifest,
) -> Result<PathBuf, String> {
    let target = dest.join(relative);
    let key = relative.to_string_lossy().replace('\\', "/");
    if let Some(other) = owned_by_other_patch(backup, &key) {
        return Err(format!(
            "{key} is already changed by another patch ({other}); remove that patch first"
        ));
    }
    if target.is_file() {
        let saved = backup.join("files").join(relative);
        if !saved.exists() {
            fs::create_dir_all(saved.parent().unwrap_or(backup)).map_err(|e| e.to_string())?;
            fs::copy(&target, &saved).map_err(|e| format!("cannot back up {key}: {e}"))?;
        }
        manifest.replaced.push(key);
    } else if target.exists() {
        return Err(format!("{key} is a folder in the game"));
    } else {
        manifest.created.push(key);
    }
    fs::create_dir_all(target.parent().unwrap_or(dest)).map_err(|e| e.to_string())?;
    Ok(target)
}

/// Writes the manifest, or rolls everything back when `result` failed.
fn finish(
    result: Result<(), String>,
    dest: &Path,
    backup: &Path,
    manifest: Manifest,
) -> Result<Manifest, String> {
    match result.and_then(|()| manifest.write(backup)) {
        Ok(()) => Ok(manifest),
        Err(error) => {
            let _ = restore(dest, backup, &manifest);
            let _ = fs::remove_dir_all(backup);
            Err(error)
        }
    }
}

/// Unpacks `archive` (a zip) into `dest`. Replaced files go to `backup/files`.
/// On any failure everything already written is rolled back.
pub fn install_zip(
    archive: &Path,
    dest: &Path,
    backup: &Path,
    tag: &str,
) -> Result<Manifest, String> {
    install_zip_from(archive, "", dest, backup, tag)
}

/// Like [`install_zip`], but takes only the files under `prefix/` in the zip
/// (empty for all of them) and unpacks them without that folder name.
pub fn install_zip_from(
    archive: &Path,
    prefix: &str,
    dest: &Path,
    backup: &Path,
    tag: &str,
) -> Result<Manifest, String> {
    let mut zip = zip::ZipArchive::new(
        File::open(archive).map_err(|e| format!("cannot open the patch: {e}"))?,
    )
    .map_err(|e| format!("the patch is not a valid zip: {e}"))?;
    if zip.len() > MAX_FILES {
        return Err("the patch holds too many files".into());
    }
    fs::create_dir_all(backup.join("files")).map_err(|e| e.to_string())?;
    let mut manifest = Manifest {
        tag: tag.to_owned(),
        ..Manifest::default()
    };
    let result = (|| -> Result<(), String> {
        let mut total = 0u64;
        let mut left = MAX_BYTES;
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
            if entry.is_dir() {
                continue;
            }
            let Some(relative) = entry.enclosed_name() else {
                return Err(format!("unsafe path in the patch: {}", entry.name()));
            };
            let relative = if prefix.is_empty() {
                relative
            } else if let Ok(inner) = relative.strip_prefix(prefix) {
                inner.to_path_buf()
            } else {
                continue;
            };
            total += entry.size();
            if total > MAX_BYTES {
                return Err("the patch is larger than 2 GiB unpacked".into());
            }
            let target = prepare(dest, backup, &relative, &mut manifest)?;
            let mut out = File::create(&target)
                .map_err(|e| format!("cannot write {}: {e}", target.display()))?;
            crate::download::copy_limited(&mut entry, &mut out, &mut left)
                .map_err(|e| format!("cannot write {}: {e}", target.display()))?;
        }
        Ok(())
    })();
    finish(result, dest, backup, manifest)
}

/// Copies every file under `src` into `dest` the same reversible way.
pub fn install_dir(src: &Path, dest: &Path, backup: &Path, tag: &str) -> Result<Manifest, String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(&path, base, out)?;
            } else if let Ok(relative) = path.strip_prefix(base) {
                out.push(relative.to_path_buf());
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(src, src, &mut files).map_err(|e| format!("cannot read the unpacked files: {e}"))?;
    if files.len() > MAX_FILES {
        return Err("too many files".into());
    }
    fs::create_dir_all(backup.join("files")).map_err(|e| e.to_string())?;
    let mut manifest = Manifest {
        tag: tag.to_owned(),
        ..Manifest::default()
    };
    let result = (|| -> Result<(), String> {
        for relative in &files {
            let target = prepare(dest, backup, relative, &mut manifest)?;
            fs::copy(src.join(relative), &target)
                .map_err(|e| format!("cannot write {}: {e}", target.display()))?;
        }
        Ok(())
    })();
    finish(result, dest, backup, manifest)
}

fn restore(dest: &Path, backup: &Path, manifest: &Manifest) -> Result<(), String> {
    let mut failed = Vec::new();
    for path in &manifest.replaced {
        let saved = backup.join("files").join(path);
        let target = dest.join(path);
        if saved.is_file() && fs::copy(&saved, &target).is_err() {
            failed.push(path.clone());
        }
    }
    for path in &manifest.created {
        let target = dest.join(path);
        let _ = fs::remove_file(&target);
        // Tidy folders the patch made, never the game's own.
        let mut parent = target.parent();
        while let Some(dir) = parent {
            if dir == dest || fs::remove_dir(dir).is_err() {
                break;
            }
            parent = dir.parent();
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("could not restore: {}", failed.join(", ")))
    }
}

/// Puts the game folder back as it was before the patch.
pub fn uninstall(dest: &Path, backup: &Path) -> Result<(), String> {
    let manifest = Manifest::read(backup).ok_or("no record of this patch to undo")?;
    restore(dest, backup, &manifest)?;
    fs::remove_dir_all(backup).map_err(|e| format!("patch removed, but its backup stayed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("deusexe-patch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn install_then_uninstall_restores_the_original_files() {
        let root = scratch("roundtrip");
        let game = root.join("System");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("DeusEx.exe"), b"original").unwrap();
        let zip = root.join("p.zip");
        make_zip(
            &zip,
            &[
                ("DeusEx.exe", b"patched"),
                ("New.u", b"added"),
                ("sub/x.dll", b"dll"),
            ],
        );
        let backup = root.join("backup");
        let manifest = install_zip(&zip, &game, &backup, "v1").unwrap();
        assert_eq!(fs::read(game.join("DeusEx.exe")).unwrap(), b"patched");
        assert_eq!(manifest.replaced, ["DeusEx.exe"]);
        assert_eq!(manifest.created.len(), 2);
        uninstall(&game, &backup).unwrap();
        assert_eq!(fs::read(game.join("DeusEx.exe")).unwrap(), b"original");
        assert!(!game.join("New.u").exists() && !game.join("sub").exists());
        assert!(!backup.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_traversal_path_rolls_everything_back() {
        let root = scratch("traversal");
        let game = root.join("System");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("a.u"), b"keep").unwrap();
        let zip = root.join("p.zip");
        make_zip(&zip, &[("a.u", b"changed"), ("../evil.dll", b"x")]);
        let error = install_zip(&zip, &game, &root.join("backup"), "v1").unwrap_err();
        assert!(error.contains("unsafe path"));
        assert_eq!(fs::read(game.join("a.u")).unwrap(), b"keep");
        assert!(!root.join("evil.dll").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn manifest_survives_a_round_trip() {
        let dir = scratch("manifest");
        let m = Manifest {
            tag: "v2".into(),
            created: vec!["a".into()],
            replaced: vec!["b".into()],
        };
        m.write(&dir).unwrap();
        assert_eq!(Manifest::read(&dir), Some(m));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_patch_cannot_take_over_a_file_another_owns() {
        let root = scratch("overlap");
        let game = root.join("System");
        fs::create_dir_all(&game).unwrap();
        let zip = root.join("p.zip");
        make_zip(&zip, &[("a.dll", b"one")]);
        install_zip(&zip, &game, &root.join("patches").join("first"), "1").unwrap();
        let second = install_zip(&zip, &game, &root.join("patches").join("second"), "1");
        assert!(second.unwrap_err().contains("another patch"));
        assert_eq!(fs::read(game.join("a.dll")).unwrap(), b"one");
        uninstall(&game, &root.join("patches").join("first")).unwrap();
        assert!(!game.join("a.dll").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    #[ignore = "downloads Kentie's D3D10 renderer"]
    fn live_kentie_d3d10_installs_and_removes() {
        let root = scratch("kentie");
        let game = root.join("System");
        fs::create_dir_all(&game).unwrap();
        let m = install_url_archive(
            "https://kentie.net/article/d3d10drv/files/d3d10drv-v29.zip",
            "1bd1973a477dcb4f07b07823503e083b7f519964ddeed940f9988a1334615f56",
            "DeusEx",
            &game,
            &root.join("backup"),
            "v29",
            |_, _| {},
        )
        .unwrap();
        assert!(game.join("d3d10drv.dll").is_file());
        assert!(game.join("D3D10Drv.int").is_file());
        assert!(!game.join("Rune").exists() && !game.join("DeusEx").exists());
        assert!(m.created.len() >= 15);
        uninstall(&game, &root.join("backup")).unwrap();
        assert!(!game.join("d3d10drv.dll").exists());
        let bad = install_url_archive(
            "https://kentie.net/article/d3d10drv/files/d3d10drv-v29.zip",
            &"0".repeat(64),
            "DeusEx",
            &game,
            &root.join("b2"),
            "v29",
            |_, _| {},
        );
        assert!(bad.is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    #[ignore = "downloads the three auto-install patches from GitHub"]
    fn live_release_patches_round_trip() {
        type Case = (&'static str, fn(&str) -> bool);
        let cases: [Case; 4] = [
            ("theastropath/DeusExeModern", |n| {
                n.eq_ignore_ascii_case("deusexemodern.zip")
            }),
            ("dsgls/DXController", |n| {
                let n = n.to_ascii_lowercase();
                n.starts_with("dxcontroller") && n.ends_with(".zip")
            }),
            ("mmdanggg2/D3D9DrvRTX", |n| {
                let n = n.to_ascii_lowercase();
                n.starts_with("d3d9drvrtx-deusex-") && n.ends_with(".zip")
            }),
            ("onnoj/DeusExEchelonRenderer", |n| {
                let n = n.to_ascii_lowercase();
                n.ends_with(".zip") && !n.contains("devtools")
            }),
        ];
        for (repo, ok) in cases {
            let root = scratch("live");
            let game = root.join("System");
            fs::create_dir_all(&game).unwrap();
            fs::write(game.join("DeusEx.exe"), b"original").unwrap();
            fs::write(game.join("DeusEx.u"), b"original").unwrap();
            let m =
                install_release(repo, false, &ok, &game, &root.join("backup"), |_, _| {}).unwrap();
            println!(
                "{repo} {}: +{} ~{}",
                m.tag,
                m.created.len(),
                m.replaced.len()
            );
            uninstall(&game, &root.join("backup")).unwrap();
            assert_eq!(fs::read(game.join("DeusEx.exe")).unwrap(), b"original");
            assert_eq!(
                fs::read_dir(&game).unwrap().count(),
                2,
                "{repo} left files behind"
            );
            let _ = fs::remove_dir_all(&root);
        }
    }
}
