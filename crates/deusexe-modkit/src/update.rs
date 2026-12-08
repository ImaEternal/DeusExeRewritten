//! Launcher self-update from the project's latest GitHub release.
//! On Windows, downloads `DeusExeInstaller.exe` to temp for the user to run
//! and cleans it up on the next launch. On Linux, extracts `deusexe` from the
//! `.tar.gz` release asset and swaps it in place.

use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::github::{self, Asset};

pub const REPO: &str = "ImaEternal/DeusExeRewritten";
const WIN_INSTALLER: &str = "DeusExeInstaller.exe";
const LINUX_BIN: &str = "deusexe";

/// `v0.5.1` or `0.5.1` as comparable numbers.
pub fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.trim().trim_start_matches('v').splitn(3, '.');
    let mut next = || parts.next()?.split(['-', '+']).next()?.parse().ok();
    Some((next()?, next()?, next()?))
}

pub fn is_newer(current: &str, tag: &str) -> bool {
    matches!((parse_version(current), parse_version(tag)), (Some(c), Some(t)) if t > c)
}

pub fn asset_ok(name: &str) -> bool {
    if cfg!(windows) {
        name == WIN_INSTALLER
    } else {
        name.starts_with("DeusExeRewritten-v") && name.ends_with("-linux-x64.tar.gz")
    }
}

pub fn windows_temp_installer() -> PathBuf {
    std::env::temp_dir().join("DeusExeInstaller-update.exe")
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

/// Downloads `asset`, checks its size and SHA-256 against GitHub's digest,
/// then either stages the Windows installer or swaps the Linux binary in place.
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

    let dl_path = if cfg!(windows) {
        windows_temp_installer()
    } else {
        std::env::temp_dir().join(format!("deusexe-update-{}.tar.gz", std::process::id()))
    };

    let result = (|| {
        crate::download::download_with_progress(&asset.url, &dl_path, progress)?;
        let bytes = fs::read(&dl_path).map_err(|e| e.to_string())?;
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
        if cfg!(windows) {
            Ok(())
        } else {
            install_linux_tar(target, &dl_path)
        }
    })();

    if !cfg!(windows) || result.is_err() {
        let _ = fs::remove_file(&dl_path);
    }
    result
}

fn install_linux_tar(target: &Path, tar_path: &Path) -> Result<(), String> {
    let stage = std::env::temp_dir().join(format!("deusexe-stage-{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
    let res = (|| {
        let out = std::process::Command::new("tar")
            .args(["-xzf"])
            .arg(tar_path)
            .arg("-C")
            .arg(&stage)
            .arg(LINUX_BIN)
            .output()
            .map_err(|e| format!("failed to run tar: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "tar extraction failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let extracted = stage.join(LINUX_BIN);
        if !extracted.is_file() {
            return Err("the update archive has no deusexe binary in it".into());
        }
        let new = path_with(target, ".new");
        fs::copy(&extracted, &new).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&new, fs::Permissions::from_mode(0o755));
        }
        swap_file(target, &new)
    })();
    let _ = fs::remove_dir_all(&stage);
    res
}

fn swap_file(target: &Path, new: &Path) -> Result<(), String> {
    let old = path_with(target, ".old");
    let _ = fs::remove_file(&old);
    if let Err(e) = fs::rename(target, &old) {
        let _ = fs::remove_file(new);
        return Err(format!("could not move the old launcher aside: {e}"));
    }
    if let Err(e) = fs::rename(new, target) {
        let _ = fs::rename(&old, target);
        let _ = fs::remove_file(new);
        return Err(format!("could not put the new launcher in place: {e}"));
    }
    Ok(())
}

/// Deletes temporary updater installers and `.old`/`.new` leftovers.
pub fn clean_old(exe: &Path) {
    let _ = fs::remove_file(path_with(exe, ".old"));
    let _ = fs::remove_file(path_with(exe, ".new"));
    let _ = fs::remove_file(windows_temp_installer());
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn only_the_platform_asset_is_an_update() {
        if cfg!(windows) {
            assert!(asset_ok("DeusExeInstaller.exe"));
            assert!(!asset_ok("DeusExeRewritten-v0.6.0-linux-x64.tar.gz"));
            assert!(!asset_ok("DeusEx.exe"));
        } else {
            assert!(asset_ok("DeusExeRewritten-v0.6.0-linux-x64.tar.gz"));
            assert!(!asset_ok("DeusExeInstaller.exe"));
            assert!(!asset_ok("other-linux-x64.tar.gz"));
        }
    }

    #[test]
    fn swap_replaces_in_place_and_cleans_up() {
        let dir = temp("swap");
        let exe = dir.join(LINUX_BIN);
        let new = path_with(&exe, ".new");
        fs::write(&exe, b"old").unwrap();
        fs::write(&new, b"new").unwrap();
        swap_file(&exe, &new).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        assert_eq!(fs::read(path_with(&exe, ".old")).unwrap(), b"old");
        assert!(!new.exists());
        clean_old(&exe);
        assert!(!path_with(&exe, ".old").exists());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_swap_restores_the_old_launcher() {
        let dir = temp("rollback");
        let exe = dir.join(LINUX_BIN);
        fs::write(&exe, b"old").unwrap();
        let missing = path_with(&exe, ".new");
        assert!(swap_file(&exe, &missing).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_update_without_a_checksum_is_refused() {
        let asset = Asset {
            name: if cfg!(windows) {
                "DeusExeInstaller.exe".into()
            } else {
                "DeusExeRewritten-v9.0.0-linux-x64.tar.gz".into()
            },
            url: "https://github.com/o/r/releases/download/v9/a.bin".into(),
            size: 1,
            digest: None,
        };
        let err = install(&temp("nodigest").join(LINUX_BIN), &asset, |_, _| {}).unwrap_err();
        assert!(err.contains("checksum"), "{err}");
    }
}
