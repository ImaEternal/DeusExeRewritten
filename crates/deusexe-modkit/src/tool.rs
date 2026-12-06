//! Standalone tools that GitHub publishes as a Windows installer (the DeusEdix
//! map editor). The installer is fetched, checked against the checksum the
//! author publishes next to it, and left in the tool's folder to be run.

use crate::github;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Fetched {
    pub tag: String,
    pub installer: PathBuf,
}

/// Tag of the newest release that has an installer.
pub fn latest_tag(repo: &str, asset_ok: &dyn Fn(&str) -> bool) -> Result<String, String> {
    github::latest_with_asset(repo, true, asset_ok).map(|(release, _)| release.tag)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The 64-digit hash at the start of a `.sha256` file.
pub fn parse_checksum(text: &str) -> Option<String> {
    let word = text.split_whitespace().next()?.to_ascii_lowercase();
    (word.len() == 64 && word.bytes().all(|b| b.is_ascii_hexdigit())).then_some(word)
}

/// A digest of what is inside a zip (every file's name and content hash),
/// for hosts whose zips are rebuilt on each request so the file's own hash
/// changes while its contents do not.
pub fn zip_content_digest(path: &Path) -> Result<String, String> {
    let mut zip = zip::ZipArchive::new(fs::File::open(path).map_err(|e| e.to_string())?)
        .map_err(|e| format!("not a readable zip: {e}"))?;
    let mut lines = Vec::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let mut hasher = Sha256::new();
        std::io::copy(&mut entry, &mut hasher).map_err(|e| e.to_string())?;
        lines.push(format!("{}\0{}\n", entry.name(), hex(&hasher.finalize())));
    }
    lines.sort();
    let mut hasher = Sha256::new();
    for line in &lines {
        hasher.update(line.as_bytes());
    }
    Ok(hex(&hasher.finalize()))
}

/// Checks `file` against a pin: a plain sha256, or `content:<digest>` for a zip.
pub fn matches_pin(file: &Path, pin: &str) -> Result<bool, String> {
    match pin.strip_prefix("content:") {
        Some(digest) => Ok(zip_content_digest(file)?.eq_ignore_ascii_case(digest)),
        None => Ok(sha256_of(file)?.eq_ignore_ascii_case(pin)),
    }
}

pub fn sha256_of(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).map_err(|e| e.to_string())?;
    Ok(hex(&hasher.finalize()))
}

/// Downloads the newest installer into `dir` and verifies it.
pub fn download_installer(
    dir: &Path,
    repo: &str,
    asset_ok: &dyn Fn(&str) -> bool,
    progress: impl FnMut(u64, u64),
) -> Result<Fetched, String> {
    let (release, asset) = github::latest_with_asset(repo, true, asset_ok)?;
    let sum_asset = release
        .assets
        .iter()
        .find(|a| a.name == format!("{}.sha256.txt", asset.name))
        .ok_or("the release publishes no checksum; refusing to run its installer")?;
    if !github::trusted_url(&asset.url) || !github::trusted_url(&sum_asset.url) {
        return Err("the download is not hosted on GitHub; refusing it".into());
    }
    if asset.name.contains(['/', '\\']) {
        return Err("unsafe file name in the release".into());
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let sum_file = dir.join("checksum.txt");
    crate::download::download_with_progress(&sum_asset.url, &sum_file, |_, _| {})?;
    let expected = parse_checksum(&fs::read_to_string(&sum_file).map_err(|e| e.to_string())?)
        .ok_or("the published checksum is unreadable")?;
    let _ = fs::remove_file(&sum_file);

    let installer = dir.join(&asset.name);
    crate::download::download_with_progress(&asset.url, &installer, progress)?;
    let actual = sha256_of(&installer)?;
    if actual != expected {
        let _ = fs::remove_file(&installer);
        return Err("the download does not match its published checksum; deleted".into());
    }
    Ok(Fetched {
        tag: release.tag,
        installer,
    })
}

pub fn read_version(dir: &Path) -> Option<String> {
    fs::read_to_string(dir.join("version.txt"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn write_version(dir: &Path, tag: &str) -> Result<(), String> {
    fs::write(dir.join("version.txt"), tag).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_files_parse_and_hash_matches() {
        let hash = "a".repeat(64);
        assert_eq!(
            parse_checksum(&format!("{hash}  setup.exe\n")),
            Some(hash.clone())
        );
        assert_eq!(parse_checksum("not a hash"), None);
        let path = std::env::temp_dir().join(format!("deusexe-sha-{}", std::process::id()));
        fs::write(&path, b"abc").unwrap();
        assert_eq!(
            sha256_of(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    #[ignore = "network: downloads the real DeusEdix installer"]
    fn live_deusedix_download_verifies() {
        let dir = std::env::temp_dir().join(format!("deusexe-edix-{}", std::process::id()));
        let ok = |n: &str| n.starts_with("DeusEdix-Setup-") && n.ends_with(".exe");
        let got = download_installer(&dir, "Gabby16Bitbox/DeusEdix", &ok, |_, _| {}).unwrap();
        println!("EDIX {} {}", got.tag, got.installer.display());
        let _ = fs::remove_dir_all(dir);
    }
}
