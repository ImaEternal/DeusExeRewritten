//! Launcher self-update from the project's latest GitHub release. The new exe
//! is staged and swapped in beside the old one, so the launcher stays in the
//! folder it was started from.

use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::github::{self, Asset};

pub const REPO: &str = "ImaEternal/DeusExeRewritten";
const EXE_NAME: &str = "deusexe-launcher.exe";
const MAX_EXE: u64 = 128 * 1024 * 1024;

/// `v0.5.1` or `0.5.1` as comparable numbers.
pub fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.trim().trim_start_matches('v').splitn(3, '.');
    let mut next = || parts.next()?.split(['-', '+']).next()?.parse().ok();
    Some((next()?, next()?, next()?))
}

pub fn is_newer(current: &str, tag: &str) -> bool {
    matches!((parse_version(current), parse_version(tag)), (Some(c), Some(t)) if t > c)
}

fn asset_ok(name: &str) -> bool {
    name.starts_with("DeusExeRewritten-v") && name.ends_with("-windows-x64.zip")
}

/// The newest release if it is strictly newer than `current`.
pub fn check(current: &str) -> Result<Option<(String, Asset)>, String> {
    let (release, asset) = github::latest_with_asset(REPO, false, &asset_ok)?;
    Ok(is_newer(current, &release.tag).then_some((release.tag, asset)))
}

fn path_with(target: &Path, suffix: &str) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Downloads `asset`, checks it against the digest GitHub reports, and swaps
/// the exe inside it in for `target`. The old exe stays as `<target>.old`
/// until [`clean_old`] runs in the new process; if the swap fails the old exe
/// is put back.
pub fn install(target: &Path, asset: &Asset, progress: impl FnMut(u64, u64)) -> Result<(), String> {
    if !github::trusted_url(&asset.url) {
        return Err("the update is not hosted on GitHub; refusing it".into());
    }
    let want = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|d| d.len() == 64)
        .ok_or("GitHub gave no checksum for the update; refusing it")?;
    let zip_path = std::env::temp_dir().join(format!("deusexe-update-{}.zip", std::process::id()));
    let result = (|| {
        crate::download::download_with_progress(&asset.url, &zip_path, progress)?;
        let bytes = fs::read(&zip_path).map_err(|e| e.to_string())?;
        if asset.size != 0 && bytes.len() as u64 != asset.size {
            return Err("the update downloaded at the wrong size".to_owned());
        }
        let got: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if !got.eq_ignore_ascii_case(want) {
            return Err("the update does not match its checksum; refusing it".to_owned());
        }
        swap_in(target, &bytes)
    })();
    let _ = fs::remove_file(&zip_path);
    result
}

fn swap_in(target: &Path, zip_bytes: &[u8]) -> Result<(), String> {
    let mut zip =
        zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    let new = path_with(target, ".new");
    let old = path_with(target, ".old");
    let mut found = false;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
        if entry.name().replace('\\', "/") != EXE_NAME {
            continue;
        }
        let mut out = fs::File::create(&new).map_err(|e| e.to_string())?;
        crate::download::copy_limited(&mut entry, &mut out, &mut MAX_EXE.clone())
            .map_err(|e| e.to_string())?;
        found = true;
        break;
    }
    if !found {
        return Err("the update has no launcher in it".into());
    }
    let _ = fs::remove_file(&old);
    // A running exe can be renamed but not overwritten.
    if let Err(e) = fs::rename(target, &old) {
        let _ = fs::remove_file(&new);
        return Err(format!("could not move the old launcher aside: {e}"));
    }
    if let Err(e) = fs::rename(&new, target) {
        let _ = fs::rename(&old, target);
        let _ = fs::remove_file(&new);
        return Err(format!("could not put the new launcher in place: {e}"));
    }
    Ok(())
}

/// Deletes the previous exe left by an update; the old process may still be
/// exiting, so a failure is ignored and retried at the next start.
pub fn clean_old(exe: &Path) {
    let _ = fs::remove_file(path_with(exe, ".old"));
    let _ = fs::remove_file(path_with(exe, ".new"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_with(name: &str, data: &[u8]) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data).unwrap();
            zip.finish().unwrap();
        }
        buf
    }

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("deusexe-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("0.5.1", "v0.5.2"));
        assert!(is_newer("0.5.9", "v0.6.0"));
        assert!(is_newer("0.9.0", "v0.10.0"));
        assert!(!is_newer("0.5.2", "v0.5.2"));
        assert!(!is_newer("0.5.2", "v0.5.1"));
        assert!(!is_newer("0.5.2", "latest"));
    }

    #[test]
    fn only_the_windows_zip_is_an_update() {
        assert!(asset_ok("DeusExeRewritten-v0.5.2-windows-x64.zip"));
        assert!(!asset_ok("DeusExeRewritten-v0.5.2-linux-x64.tar.gz"));
        assert!(!asset_ok("other-windows-x64.zip"));
    }

    #[test]
    fn swap_replaces_in_place_and_cleans_up() {
        let dir = temp("swap");
        let exe = dir.join(EXE_NAME);
        fs::write(&exe, b"old").unwrap();
        swap_in(&exe, &zip_with(EXE_NAME, b"new")).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        assert_eq!(fs::read(path_with(&exe, ".old")).unwrap(), b"old");
        assert!(!path_with(&exe, ".new").exists());
        clean_old(&exe);
        assert!(!path_with(&exe, ".old").exists());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_zip_without_the_launcher_leaves_the_old_one() {
        let dir = temp("nolauncher");
        let exe = dir.join(EXE_NAME);
        fs::write(&exe, b"old").unwrap();
        assert!(swap_in(&exe, &zip_with("README.md", b"x")).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_swap_restores_the_old_launcher() {
        let dir = temp("rollback");
        let exe = dir.join(EXE_NAME);
        fs::write(&exe, b"old").unwrap();
        // A directory where `.new` must be created makes the second rename impossible.
        let bytes = zip_with(EXE_NAME, b"new");
        fs::create_dir(path_with(&exe, ".new")).unwrap();
        assert!(swap_in(&exe, &bytes).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_update_without_a_checksum_is_refused() {
        let asset = Asset {
            name: "DeusExeRewritten-v9.0.0-windows-x64.zip".into(),
            url: "https://github.com/o/r/releases/download/v9/a.zip".into(),
            size: 1,
            digest: None,
        };
        let err = install(&temp("nodigest").join(EXE_NAME), &asset, |_, _| {}).unwrap_err();
        assert!(err.contains("checksum"), "{err}");
    }
}
