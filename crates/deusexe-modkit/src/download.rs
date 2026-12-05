//! ModDB link resolution, archive download and safe ZIP installation.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::mods;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) DeusExeLauncher/0.1";
const MAX_ARCHIVE: u64 = 2 * 1024 * 1024 * 1024;

/// Finds `downloads/start/<id>` links and returns them absolute.
pub fn download_links(html: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = html;
    while let Some(index) = rest.find("downloads/start/") {
        let after = &rest[index + "downloads/start/".len()..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            let link = format!("https://www.moddb.com/downloads/start/{digits}");
            if !links.contains(&link) {
                links.push(link);
            }
        }
        rest = after;
    }
    links
}

/// Fetches a ModDB mod page and looks for a direct download. ModDB fronts the
/// site with a Cloudflare challenge for non-browser clients, so a 403 here is
/// expected and surfaced to the UI with a manual fallback.
pub fn resolve_downloads(page_url: &str) -> Result<Vec<String>, String> {
    let page = fetch_text(page_url)?;
    let mut links = download_links(&page);
    if links.is_empty() {
        let downloads = format!("{}/downloads", page_url.trim_end_matches('/'));
        if let Ok(text) = fetch_text(&downloads) {
            links = download_links(&text);
        }
    }
    if links.is_empty() {
        return Err(format!(
            "no direct download links found on {page_url} (ModDB may be blocking automated downloads)"
        ));
    }
    Ok(links)
}

pub fn fetch_text(url: &str) -> Result<String, String> {
    let response = ureq::get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "text/html,application/xhtml+xml")
        .timeout(Duration::from_secs(30))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("{url} returned HTTP {code}"),
            ureq::Error::Transport(t) => format!("{url}: {t}"),
        })?;
    response
        .into_string()
        .map_err(|e| format!("could not read {url}: {e}"))
}

pub fn download(url: &str, dest: &Path) -> Result<(), String> {
    let response = ureq::get(url)
        .set("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(300))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("download returned HTTP {code}"),
            ureq::Error::Transport(t) => format!("download failed: {t}"),
        })?;
    if response
        .header("content-length")
        .and_then(|v| v.parse::<u64>().ok())
        .is_some_and(|length| length > MAX_ARCHIVE)
    {
        return Err("archive is larger than the 2 GiB limit".into());
    }
    let mut reader = response.into_reader().take(MAX_ARCHIVE + 1);
    let mut out = File::create(dest).map_err(|e| format!("cannot create download: {e}"))?;
    let written = std::io::copy(&mut reader, &mut out)
        .map_err(|e| format!("download interrupted: {e}"))?;
    if written > MAX_ARCHIVE {
        let _ = std::fs::remove_file(dest);
        return Err("archive is larger than the 2 GiB limit".into());
    }
    Ok(())
}

/// Downloads `url` to a temporary file, then installs it as `mod_name`.
pub fn install_from_url(game_root: &Path, mod_name: &str, url: &str) -> Result<PathBuf, String> {
    let temp = TempDir::new("download")?;
    let archive = temp.path().join("mod.zip");
    download(url, &archive)?;
    install_archive(game_root, mod_name, &archive)
}

/// Extracts a ZIP and moves the folder that contains `System` into
/// `game_root/mod_name`. Existing installs are never overwritten.
pub fn install_archive(
    game_root: &Path,
    mod_name: &str,
    archive: &Path,
) -> Result<PathBuf, String> {
    if !mods::valid_mod_name(mod_name) {
        return Err(format!("'{mod_name}' is not a valid mod folder name"));
    }
    let target = game_root.join(mod_name);
    if target.exists() {
        return Err(format!("'{mod_name}' is already installed"));
    }

    let temp = TempDir::new("extract")?;
    extract_zip(archive, temp.path())?;
    let content = find_content_root(temp.path())?;

    std::fs::create_dir_all(game_root).map_err(|e| e.to_string())?;
    match std::fs::rename(&content, &target) {
        Ok(()) => {}
        Err(_) => {
            copy_dir(&content, &target)?;
        }
    }
    Ok(target)
}

fn extract_zip(archive: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(archive).map_err(|e| format!("cannot open archive: {e}"))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("not a readable ZIP archive: {e}"))?;

    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|e| format!("corrupt archive entry: {e}"))?;
        let Some(relative) = entry.enclosed_name() else {
            return Err("archive contains an unsafe path".into());
        };
        let out_path = dest.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = File::create(&out_path).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn find_content_root(extracted: &Path) -> Result<PathBuf, String> {
    if extracted.join("System").is_dir() {
        return Ok(extracted.to_path_buf());
    }
    let mut candidates: Vec<PathBuf> = std::fs::read_dir(extracted)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && path.join("System").is_dir())
        .collect();
    candidates.sort();
    match candidates.len() {
        1 => Ok(candidates.remove(0)),
        0 => Err("archive has no folder containing a System directory".into()),
        _ => Err("archive contains several mod folders; install it manually".into()),
    }
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(from).map_err(|e| e.to_string())?.flatten() {
        let source = entry.path();
        let dest = to.join(entry.file_name());
        if source.is_dir() {
            copy_dir(&source, &dest)?;
        } else {
            std::fs::copy(&source, &dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Result<Self, String> {
        let mut path = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        path.push(format!("deusexe-{label}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "deusexe-dl-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_zip(path: &Path, files: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options =
            zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in files {
            zip.start_file(*name, options).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn finds_and_deduplicates_start_links() {
        let html = r#"
            <a href="/downloads/start/12345">Download</a>
            <a href="https://www.moddb.com/downloads/start/67890/mirror">Mirror</a>
            <a href="/downloads/start/12345">Duplicate</a>
            <a href="/downloads/start/abc">Bad</a>
        "#;
        assert_eq!(
            download_links(html),
            vec![
                "https://www.moddb.com/downloads/start/12345",
                "https://www.moddb.com/downloads/start/67890",
            ]
        );
    }

    #[test]
    fn installs_the_folder_that_contains_system() {
        let root = temp("install");
        let game = root.join("game");
        std::fs::create_dir_all(&game).unwrap();
        let archive = root.join("mod.zip");
        write_zip(
            &archive,
            &[
                ("GMDX/System/GMDX.u", b"package"),
                ("GMDX/Textures/GMDX.utx", b"texture"),
            ],
        );

        let installed = install_archive(&game, "GMDX", &archive).unwrap();
        assert!(installed.join("System/GMDX.u").is_file());
        assert!(installed.join("Textures/GMDX.utx").is_file());
        assert!(install_archive(&game, "GMDX", &archive).is_err());
    }

    #[test]
    fn rejects_zip_slip() {
        let root = temp("slip");
        let archive = root.join("evil.zip");
        write_zip(&archive, &[("../escape.txt", b"x")]);
        let game = root.join("game");
        std::fs::create_dir_all(&game).unwrap();
        let error = install_archive(&game, "Evil", &archive).unwrap_err();
        assert!(error.contains("unsafe"), "{error}");
        assert!(!root.join("escape.txt").exists());
    }

    #[test]
    fn rejects_archives_without_a_mod_folder() {
        let root = temp("nomod");
        let archive = root.join("plain.zip");
        write_zip(&archive, &[("readme.txt", b"hi")]);
        let error = install_archive(&root, "Mod", &archive).unwrap_err();
        assert!(error.contains("System"), "{error}");
    }
}
