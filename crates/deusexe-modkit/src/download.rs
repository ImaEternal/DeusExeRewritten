//! ModDB resolution, archive download and safe installation.
//!
//! ModDB's HTML pages sit behind a browser check, but its RSS feeds and the
//! `downloads/start/<id>` → `/downloads/mirror/...` → CDN chain are reachable
//! without a session, so a curated file id is enough for a one-click install.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use crate::mods;

/// Keeps helper programs (7-Zip, reg) from opening a console window.
pub fn quiet(command: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

/// Unpacked output of one archive may not exceed this many bytes.
const MAX_UNPACKED: u64 = 24 * 1024 * 1024 * 1024;

/// Copies `reader` into `writer`, charging the bytes against `left`.
pub fn copy_limited(
    reader: &mut (impl Read + ?Sized),
    writer: &mut impl Write,
    left: &mut u64,
) -> std::io::Result<()> {
    let copied = std::io::copy(
        &mut Read::take(&mut *reader, left.saturating_add(1)),
        writer,
    )?;
    if copied > *left {
        return Err(std::io::Error::other("archive unpacks to too much data"));
    }
    *left -= copied;
    Ok(())
}

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) DeusExeLauncher/0.1";
const MAX_ARCHIVE: u64 = 4 * 1024 * 1024 * 1024;
const MODDB: &str = "https://www.moddb.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Zip,
    SevenZip,
    Rar,
    Wim,
    Installer,
    Unknown,
}

/// Finds `downloads/start/<id>` links and returns them absolute.
pub fn download_links(html: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = html;
    while let Some(index) = rest.find("downloads/start/") {
        let after = &rest[index + "downloads/start/".len()..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            let link = format!("{MODDB}/downloads/start/{digits}");
            if !links.contains(&link) {
                links.push(link);
            }
        }
        rest = after;
    }
    links
}

/// The mirror link from a `downloads/start/<id>` page.
pub fn mirror_path(html: &str) -> Option<String> {
    let mut rest = html;
    while let Some(index) = rest.find("/downloads/mirror/") {
        let after = &rest[index..];
        let end = after
            .find(|c: char| c == '"' || c == '\'' || c == '<' || c.is_whitespace())
            .unwrap_or(after.len());
        let path = &after[..end];
        if path.len() > "/downloads/mirror/".len() {
            return Some(path.to_owned());
        }
        rest = &after[1..];
    }
    None
}

pub fn mirror_link(html: &str) -> Option<String> {
    mirror_path(html).map(|path| format!("{MODDB}{path}"))
}

pub fn fetch_text(url: &str) -> Result<String, String> {
    let response = ureq::get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "text/html,application/xhtml+xml")
        .set("Accept-Language", "en-US,en;q=0.9")
        .set("Referer", "https://www.moddb.com/")
        .set("Sec-Fetch-Dest", "document")
        .set("Sec-Fetch-Mode", "navigate")
        .set("Sec-Fetch-Site", "same-origin")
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

/// Turns a ModDB file id into the mirror URL that redirects to the archive.
pub fn resolve_file(id: u32) -> Result<String, String> {
    resolve_file_at(MODDB, id)
}

fn resolve_file_at(base: &str, id: u32) -> Result<String, String> {
    let page = fetch_text(&format!("{base}/downloads/start/{id}"))?;
    mirror_path(&page)
        .map(|path| format!("{base}{path}"))
        .ok_or_else(|| {
            format!("no mirror link on downloads/start/{id}; the file may have been removed")
        })
}

/// Downloads `url` (following ModDB's mirror redirect) and returns the final
/// URL, which is also where the file name and format come from.
pub fn download(url: &str, dest: &Path) -> Result<String, String> {
    download_with_progress(url, dest, |_, _| {})
}

/// Downloads with byte progress. `total` is 0 when the server did not send a
/// Content-Length.
pub fn download_with_progress(
    url: &str,
    dest: &Path,
    mut progress: impl FnMut(u64, u64),
) -> Result<String, String> {
    if let Ok(Some(final_url)) = parallel_download(url, dest, &mut progress) {
        return Ok(final_url);
    }
    let response = ureq::get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "*/*")
        .set("Referer", "https://www.moddb.com/")
        .timeout(Duration::from_secs(600))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("download returned HTTP {code}"),
            ureq::Error::Transport(t) => format!("download failed: {t}"),
        })?;
    let final_url = response.get_url().to_owned();
    if response
        .header("content-length")
        .and_then(|v| v.parse::<u64>().ok())
        .is_some_and(|length| length > MAX_ARCHIVE)
    {
        return Err("archive is larger than the 4 GiB limit".into());
    }
    let total = response
        .header("content-length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let mut reader = response.into_reader();
    let mut out = File::create(dest).map_err(|e| format!("cannot create download: {e}"))?;
    let mut written = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = std::io::Read::read(&mut reader, &mut buffer)
            .map_err(|e| format!("download interrupted: {e}"))?;
        if read == 0 {
            break;
        }
        out.write_all(&buffer[..read])
            .map_err(|e| format!("download interrupted: {e}"))?;
        written += read as u64;
        if written > MAX_ARCHIVE {
            break;
        }
        progress(written, total);
    }
    if written > MAX_ARCHIVE {
        let _ = std::fs::remove_file(dest);
        return Err("archive is larger than the 4 GiB limit".into());
    }
    Ok(final_url)
}

/// One-click install from a curated ModDB file id.
pub fn moddb_install(game_root: &Path, mod_name: &str, file_id: u32) -> Result<PathBuf, String> {
    moddb_install_with_progress(game_root, mod_name, file_id, None, |_, _| {})
}

/// `overlay` is the content folder name for mods that unpack into the game
/// folder itself (see [`install_overlay`]); `None` installs a mod folder.
pub fn moddb_install_with_progress(
    game_root: &Path,
    mod_name: &str,
    file_id: u32,
    overlay: Option<&str>,
    progress: impl FnMut(u64, u64),
) -> Result<PathBuf, String> {
    moddb_install_at(MODDB, game_root, mod_name, file_id, overlay, progress)
}

fn moddb_install_at(
    base: &str,
    game_root: &Path,
    mod_name: &str,
    file_id: u32,
    overlay: Option<&str>,
    progress: impl FnMut(u64, u64),
) -> Result<PathBuf, String> {
    let mirror = resolve_file_at(base, file_id)?;
    let temp = TempDir::new("download")?;
    let archive = temp.path().join("mod.download");
    let final_url = download_with_progress(&mirror, &archive, progress)?;
    let extension = match format_for(&final_url) {
        Format::Zip => "zip",
        Format::SevenZip => "7z",
        Format::Rar => "rar",
        Format::Wim => "wim",
        Format::Installer => "exe",
        Format::Unknown => return Err(format!("unsupported download format: {final_url}")),
    };
    let named = temp.path().join(format!("mod.{extension}"));
    std::fs::rename(&archive, &named).map_err(|e| format!("cannot prepare archive: {e}"))?;
    let result = match overlay {
        Some(folder) => install_overlay(game_root, folder, &named),
        None => install_archive(game_root, mod_name, &named),
    }
    .map_err(|error| format!("{error} (downloaded {final_url})"));
    if (result.is_err() || std::env::var_os("DEUSEXE_KEEP_ALL").is_some())
        && let Some(keep) = std::env::var_os("DEUSEXE_KEEP_FAILED")
    {
        let _ = std::fs::create_dir_all(&keep);
        let _ = std::fs::copy(
            &named,
            std::path::Path::new(&keep).join(format!("{mod_name}.{extension}")),
        );
    }
    result
}

/// Latest release id from the mod's public download RSS feed. Used for
/// catalog entries whose primary file is not curated.
pub fn latest_file_id(page_url: &str) -> Result<u32, String> {
    let slug = page_url
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("");
    let feed = format!("https://rss.moddb.com/mods/{slug}/downloads/feed/rss.xml");
    let xml = fetch_text(&feed)?;
    let mut fallback = None;
    let mut chosen = None;
    for item in xml.split("<item>").skip(1) {
        let Some(end) = item.find("</item>") else {
            continue;
        };
        let item = &item[..end];
        let title_start = item.find("<title>").map(|i| i + 7);
        let title_end = item.find("</title>");
        let title = match (title_start, title_end) {
            (Some(start), Some(end)) if end > start => item[start..end].to_ascii_lowercase(),
            _ => String::new(),
        };
        let Some(guid_start) = item.find("<guid") else {
            continue;
        };
        let Some(guid_open) = item[guid_start..].find('>') else {
            continue;
        };
        let after = &item[guid_start + guid_open + 1..];
        let Some(guid_end) = after.find('<') else {
            continue;
        };
        let guid = after[..guid_end].trim();
        let Some(id_text) = guid.strip_prefix("downloads") else {
            continue;
        };
        let digits: String = id_text.chars().take_while(|c| c.is_ascii_digit()).collect();
        let Ok(id) = digits.parse::<u32>() else {
            continue;
        };
        fallback.get_or_insert(id);
        let preferred = title.contains("full")
            || title.contains("release")
            || title.contains("1.0")
            || title.contains("v1");
        let discouraged = title.contains("patch")
            || title.contains("update")
            || title.contains("demo")
            || title.contains("sdk")
            || title.contains("beta")
            || title.contains("test")
            || title.contains("alpha")
            || title.contains("hotfix")
            || title.contains("shader")
            || title.contains("torrent")
            || title.contains("voiceover")
            || title.contains("voice over")
            || title.contains("language")
            || title.contains("russian");
        if preferred && !discouraged {
            return Ok(id);
        }
        if !discouraged {
            chosen.get_or_insert(id);
        }
    }
    chosen
        .or(fallback)
        .ok_or_else(|| format!("no downloads listed for {slug}"))
}

fn write_at(file: &std::fs::File, buffer: &[u8], offset: u64) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileExt;
        file.write_at(buffer, offset).map(|_| ())
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileExt;
        file.seek_write(buffer, offset).map(|_| ())
    }
}

/// Four parallel HTTP range requests for large files. Returns Ok(None) when
/// the server does not advertise ranges or anything fails, so the caller can
/// fall back to a single stream.
fn parallel_download(
    url: &str,
    dest: &Path,
    progress: &mut impl FnMut(u64, u64),
) -> Result<Option<String>, String> {
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;

    let agent = ureq::AgentBuilder::new().build();
    let probe = agent
        .get(url)
        .set("User-Agent", USER_AGENT)
        .set("Referer", "https://www.moddb.com/")
        .set("Range", "bytes=0-0")
        .timeout(Duration::from_secs(30))
        .call()
        .map_err(|e| format!("probe failed: {e}"))?;
    if probe.status() != 206 {
        return Ok(None);
    }
    let total = probe
        .header("content-range")
        .and_then(|v| v.rsplit('/').next())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let final_url = probe.get_url().to_owned();
    drop(probe);
    if !(16 * 1024 * 1024..=MAX_ARCHIVE).contains(&total) {
        return Ok(None);
    }

    let file = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    file.set_len(total).map_err(|e| e.to_string())?;
    let file = Arc::new(file);
    let done = Arc::new(AtomicU64::new(0));
    let (tx, rx) = std::sync::mpsc::channel::<u64>();
    let threads = 4u64;
    let chunk = total / threads;

    let mut handles = Vec::new();
    for index in 0..threads {
        let start = index * chunk;
        let end = if index == threads - 1 {
            total - 1
        } else {
            start + chunk - 1
        };
        let file = file.clone();
        let done = done.clone();
        let tx = tx.clone();
        let agent = agent.clone();
        let url = final_url.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let response = agent
                .get(&url)
                .set("User-Agent", USER_AGENT)
                .set("Referer", "https://www.moddb.com/")
                .set("Range", &format!("bytes={start}-{end}"))
                .timeout(Duration::from_secs(600))
                .call()
                .map_err(|e| format!("range download failed: {e}"))?;
            if response.status() != 206 {
                return Err("server ignored range request".into());
            }
            let mut reader = response.into_reader();
            let mut offset = start;
            let mut buffer = [0u8; 64 * 1024];
            loop {
                let read =
                    std::io::Read::read(&mut reader, &mut buffer).map_err(|e| e.to_string())?;
                if read == 0 {
                    break;
                }
                write_at(&file, &buffer[..read], offset).map_err(|e| e.to_string())?;
                offset += read as u64;
                done.fetch_add(read as u64, std::sync::atomic::Ordering::Relaxed);
                let _ = tx.send(read as u64);
            }
            if offset != end + 1 {
                return Err("range download ended early".into());
            }
            Ok(())
        }));
    }
    drop(tx);

    loop {
        match rx.recv_timeout(Duration::from_millis(250)) {
            Ok(_) => {
                progress(
                    done.load(std::sync::atomic::Ordering::Relaxed).min(total),
                    total,
                );
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if handles.iter().all(|h| h.is_finished()) {
                    while rx.try_recv().is_ok() {}
                    break;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    let mut failed = false;
    for handle in handles {
        match handle.join() {
            Ok(Ok(())) => {}
            _ => failed = true,
        }
    }
    if failed {
        let _ = std::fs::remove_file(dest);
        return Ok(None);
    }
    progress(total, total);
    Ok(Some(final_url))
}

pub fn format_for(url: &str) -> Format {
    let path = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
    if path.ends_with(".zip") || path.ends_with(".torrent.zip") {
        Format::Zip
    } else if path.ends_with(".7z") {
        Format::SevenZip
    } else if path.ends_with(".rar") {
        Format::Rar
    } else if path.ends_with(".wim") {
        Format::Wim
    } else if path.ends_with(".exe") || path.ends_with(".msi") {
        Format::Installer
    } else {
        Format::Unknown
    }
}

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
    extract_archive(archive, temp.path())?;
    let content = match find_content_root(temp.path()) {
        Ok(content) => content,
        Err(root_error) => resolve_fallback(temp.path(), root_error)?,
    };

    remove_stream_leftovers(&content);
    std::fs::create_dir_all(game_root).map_err(|e| e.to_string())?;
    if std::fs::rename(&content, &target).is_err() {
        // Cross-device move: a half-copied folder would show up as a broken
        // "installed" mod and block a retry, so undo it on failure.
        if let Err(error) = copy_dir(&content, &target) {
            let _ = std::fs::remove_dir_all(&target);
            return Err(error);
        }
    }
    Ok(target)
}

/// For mods built to be unpacked into the game folder itself (a `System`
/// folder with their own exe next to a content folder). Files the game
/// already has are kept, so the base game's own libraries are never replaced.
/// Returns the content folder `folder`.
pub fn install_overlay(game_root: &Path, folder: &str, archive: &Path) -> Result<PathBuf, String> {
    let target = game_root.join(folder);
    if target.exists() {
        return Err(format!("'{folder}' is already installed"));
    }
    let temp = TempDir::new("overlay")?;
    extract_archive(archive, temp.path())?;
    let root = temp.path().to_path_buf();
    if !root.join(folder).is_dir() {
        return Err(format!("the download has no '{folder}' folder"));
    }
    remove_stream_leftovers(&root);
    let mut created: Vec<PathBuf> = Vec::new();
    let mut conflicts: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(&root)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Packaging tools and loose files at the top are not part of the mod.
        if !entry.path().is_dir() || name.contains("Setup Creator") {
            continue;
        }
        copy_missing(
            &entry.path(),
            &game_root.join(&name),
            Path::new(&name),
            &mut created,
            &mut conflicts,
        )?;
    }
    // The base game's own copies of anything the mod collides with, plus its core configs the mod may rewrite.
    conflicts.extend(["System/DeusEx.ini", "System/User.ini"].map(PathBuf::from));
    crate::mods::write_overlay_backup(game_root, folder, &conflicts)?;
    // Remembered so removing the mod takes out exactly what it added (and nothing the game or other mods own).
    crate::mods::write_overlay_manifest(game_root, folder, &created)?;
    Ok(target)
}

/// Copies `from` into `to`, leaving files that already exist untouched. `rel` is `to` relative to the game folder;
/// every file actually written is added to `created`.
fn copy_missing(
    from: &Path,
    to: &Path,
    rel: &Path,
    created: &mut Vec<PathBuf>,
    conflicts: &mut Vec<PathBuf>,
) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(from)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let source = entry.path();
        let dest = to.join(entry.file_name());
        let dest_rel = rel.join(entry.file_name());
        if source.is_dir() {
            copy_missing(&source, &dest, &dest_rel, created, conflicts)?;
        } else if !dest.exists() {
            std::fs::copy(&source, &dest).map_err(|e| e.to_string())?;
            created.push(dest_rel);
        } else {
            conflicts.push(dest_rel);
        }
    }
    Ok(())
}

pub fn extract_archive(archive: &Path, dest: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    match format_for(&archive.to_string_lossy()) {
        Format::Zip => extract_zip(archive, dest),
        Format::SevenZip => extract_7z(archive, dest),
        Format::Rar => extract_with_7z(archive, dest),
        Format::Wim => extract_with_7z(archive, dest),
        Format::Installer => extract_installer(archive, dest),
        Format::Unknown => Err("unsupported archive format".into()),
    }
}

fn extract_installer(installer: &Path, dest: &Path) -> Result<(), String> {
    let head = read_head(installer, 4 * 1024 * 1024)?;
    // A WinZip self-extractor is a ZIP behind a stub; the zip reader finds
    // its central directory at the end of the file.
    if File::open(installer)
        .ok()
        .and_then(|f| zip::ZipArchive::new(f).ok())
        .is_some()
    {
        return extract_zip(installer, dest);
    }
    if let Some(offset) = seven_zip_sfx_offset(&head) {
        return extract_7z_sfx(installer, offset, dest);
    }
    if inno::Inno::open(installer).is_ok() {
        return extract_inno(installer, dest);
    }
    let looks_nsis = head.windows(8).any(|window| window == b"Nullsoft")
        || head.windows(4).any(|window| window == b"NSIS");
    if looks_nsis {
        match extract_nsis(installer, dest) {
            Ok(()) => return Ok(()),
            Err(nsis_error) => {
                // Exotic NSIS builds may still fail; 7-Zip reads those as well.
                return extract_with_7z(installer, dest).map_err(|seven_error| {
                    format!("NSIS parser: {nsis_error}; 7-Zip: {seven_error}")
                });
            }
        }
    }
    extract_with_7z(installer, dest)
        .map_err(|e| format!("installer is not extractable automatically: {e}"))
}

fn extract_with_7z(installer: &Path, dest: &Path) -> Result<(), String> {
    let tool = find_7z().ok_or("7-Zip is not installed")?;
    // unrar reads the RAR variants a stock 7-Zip build refuses.
    if installer
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("rar"))
        && quiet(&mut std::process::Command::new("unrar"))
            .args(["x", "-o+", "-y"])
            .arg(installer)
            .arg(format!("{}/", dest.display()))
            .output()
            .is_ok_and(|o| o.status.success())
    {
        return Ok(());
    }
    let output = quiet(&mut std::process::Command::new(&tool))
        .arg("x")
        .arg("-y")
        .arg(format!("-o{}", dest.display()))
        .arg(installer)
        .output()
        .map_err(|e| format!("could not run {}: {e}", tool.display()))?;
    if output.status.success() {
        Ok(())
    } else {
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        let detail: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| l.contains("ERROR") || l.contains("Can not") || l.contains("Unsupported"))
            .take(3)
            .collect();
        Err(format!(
            "{} exited with {} ({})",
            tool.display(),
            output.status,
            detail.join("; ")
        ))
    }
}

fn find_7z() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("DEUSEXE_7Z") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    #[cfg(windows)]
    if let Some(path) = bundled_7z() {
        return Some(path);
    }
    let mut candidates: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths)
                .flat_map(|dir| ["7z", "7za", "7z.exe", "7za.exe"].map(|name| dir.join(name)))
                .collect()
        })
        .unwrap_or_default();
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(dir) = std::env::var_os(var) {
            candidates.push(PathBuf::from(dir).join("7-Zip").join("7z.exe"));
        }
    }
    candidates.into_iter().find(|path| path.is_file())
}

/// The console binaries shipped with the launcher, unpacked once per session
/// so WIM and old NSIS extraction work without a separate 7-Zip install.
#[cfg(windows)]
fn bundled_7z() -> Option<PathBuf> {
    const EXE: &[u8] = include_bytes!("../assets/7zip/7z.exe");
    const DLL: &[u8] = include_bytes!("../assets/7zip/7z.dll");
    let dir = std::env::temp_dir().join("deusexe-7zip-2301");
    let exe = dir.join("7z.exe");
    if !exe.is_file() {
        std::fs::create_dir_all(&dir).ok()?;
        std::fs::write(&exe, EXE).ok()?;
        std::fs::write(dir.join("7z.dll"), DLL).ok()?;
    }
    Some(exe)
}

fn seven_zip_sfx_offset(head: &[u8]) -> Option<u64> {
    const SIGNATURE: [u8; 6] = [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C];
    let mut start = 0;
    while let Some(position) = head[start..]
        .windows(SIGNATURE.len())
        .position(|window| window == SIGNATURE)
    {
        let offset = start + position;
        // The 20 bytes after version+CRC are covered by StartHeaderCRC; this
        // rejects the signature bytes that occur inside SFX config data.
        if offset + 32 <= head.len() {
            let expected = u32::from_le_bytes(head[offset + 8..offset + 12].try_into().ok()?);
            let actual = crc32fast::hash(&head[offset + 12..offset + 32]);
            if expected == actual {
                return Some(offset as u64);
            }
        }
        start = offset + 1;
    }
    None
}

fn extract_7z_sfx(installer: &Path, offset: u64, dest: &Path) -> Result<(), String> {
    use std::io::{Seek, SeekFrom};
    let mut source = File::open(installer).map_err(|e| e.to_string())?;
    source
        .seek(SeekFrom::Start(offset))
        .map_err(|e| e.to_string())?;
    let temp = TempDir::new("sfx")?;
    let payload = temp.path().join("payload.7z");
    let mut out = File::create(&payload).map_err(|e| e.to_string())?;
    std::io::copy(&mut source, &mut out).map_err(|e| e.to_string())?;
    drop(out);
    extract_7z(&payload, dest)
}

fn read_head(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut head = vec![0u8; limit];
    let read = file.read(&mut head).map_err(|e| e.to_string())?;
    head.truncate(read);
    Ok(head)
}

fn extract_inno(installer: &Path, dest: &Path) -> Result<(), String> {
    let mut inno = inno::Inno::open(installer)
        .map_err(|e| format!("cannot read Inno Setup installer: {e}"))?;
    for item in inno.files() {
        let (entry, data) = item.map_err(|e| format!("could not extract Inno file: {e}"))?;
        let Some(name) = entry.file().normalized_destination() else {
            continue;
        };
        let normalized = name.replace('\\', "/");
        let Some(relative) = safe_relative(&normalized) else {
            return Err("installer contains an unsafe path".into());
        };
        let out_path = dest.join(relative);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&out_path, data).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn extract_nsis(installer: &Path, dest: &Path) -> Result<(), String> {
    // The NSIS parser needs the whole installer in memory. For big installers
    // try 7-Zip first (it streams from disk) and keep the parser as fallback.
    const NSIS_IN_MEMORY_LIMIT: u64 = 512 * 1024 * 1024;
    let size = std::fs::metadata(installer)
        .map_err(|e| e.to_string())?
        .len();
    if size > NSIS_IN_MEMORY_LIMIT {
        // Accept 7-Zip's result only if it produced a usable mod layout;
        // otherwise wipe its partial output so the parser starts clean.
        let attempt = extract_with_7z(installer, dest);
        if attempt.is_ok() && find_content_root(dest).is_ok() {
            return Ok(());
        }
        return Err(match attempt {
            Err(error) => {
                format!("installer is too large to read in memory and 7-Zip failed: {error}")
            }
            Ok(()) => {
                "installer is too large to read in memory and 7-Zip found no mod in it".into()
            }
        });
    }
    let data = std::fs::read(installer).map_err(|e| format!("cannot read installer: {e}"))?;
    const NSIS_BUDGET: usize = if usize::BITS >= 64 {
        8 * 1024 * 1024 * 1024
    } else {
        1536 * 1024 * 1024
    };
    let archive = nsis::NsisInstaller::builder(&data)
        .max_decompressed_size(NSIS_BUDGET)
        .parse()
        .map_err(|e| format!("cannot parse NSIS installer: {e}"))?;
    if archive.is_uninstaller() {
        return Err("installer is an uninstaller".into());
    }
    for file in archive.files() {
        let file = file.map_err(|e| format!("could not read NSIS file: {e}"))?;
        let name = file
            .dest_path()
            .map_err(|e| format!("could not read NSIS destination: {e}"))?
            .to_path()
            .replace('\\', "/");
        let Some(relative) = safe_relative(&name) else {
            return Err("installer contains an unsafe path".into());
        };
        let out_path = dest.join(relative);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let content = file
            .decompress()
            .map_err(|e| format!("could not decompress NSIS entry: {e}"))?;
        std::fs::write(&out_path, content).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// WIM files from a Steam content package are applied in order: stock first,
/// then patches, then metadata.
fn find_wims(dir: &Path) -> Vec<PathBuf> {
    let mut wims: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("wim"))
        })
        .collect();
    wims.sort_by_key(|path| {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let rank = if name.contains("stock") {
            0
        } else if name.contains("patch") {
            1
        } else if name.contains("steam") {
            2
        } else {
            3
        };
        (rank, name)
    });
    wims
}

/// Everything an archive that is not a ready mod folder can still be: disc
/// images, installers (one or several), zips inside the zip, or loose files.
fn resolve_fallback(root: &Path, root_error: String) -> Result<PathBuf, String> {
    let inner = root.join("__inner");
    let wims = find_wims(root);
    if !wims.is_empty() {
        for wim in wims {
            extract_with_7z(&wim, &inner)?;
        }
    } else {
        let installers = find_installers(root)?;
        let mut failures = Vec::new();
        let mut extracted = false;
        for installer in &installers {
            match extract_installer(installer, &inner) {
                Ok(()) => extracted = true,
                Err(error) => failures.push(error),
            }
        }
        for zip in find_by_extension(root, "zip") {
            if extract_zip(&zip, &inner).is_ok() {
                extracted = true;
            }
        }
        if !extracted {
            return match failures.into_iter().next() {
                Some(error) => Err(error),
                None => crate::layout::organize_flat(root, &root.join("__flat"))?.ok_or(root_error),
            };
        }
    }
    match find_content_root(&inner) {
        Ok(found) => Ok(found),
        Err(_) => crate::layout::organize_flat(&inner, &root.join("__flat"))?
            .or(crate::layout::organize_flat(root, &root.join("__flat"))?)
            .ok_or(root_error),
    }
}

fn find_by_extension(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)))
        .collect();
    found.sort();
    found
}

fn find_installers(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut all = find_by_extension(dir, "exe");
    all.extend(find_by_extension(dir, "msi"));
    all.sort();
    Ok(all)
}

fn extract_zip(archive: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(archive).map_err(|e| format!("cannot open archive: {e}"))?;
    let mut zip =
        zip::ZipArchive::new(file).map_err(|e| format!("not a readable ZIP archive: {e}"))?;

    let mut left = MAX_UNPACKED;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|e| format!("corrupt archive entry: {e}"))?;
        if entry.name().trim_matches('/').is_empty() {
            continue; // some zippers add a bare root entry
        }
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
        copy_limited(&mut entry, &mut out, &mut left).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn extract_7z(archive: &Path, dest: &Path) -> Result<(), String> {
    let mut left = MAX_UNPACKED;
    sevenz_rust::decompress_file_with_extract_fn(archive, dest, |entry, reader, _suggested| {
        if entry.name().is_empty() {
            return Ok(true);
        }
        let Some(relative) = safe_relative(entry.name()) else {
            return Err(sevenz_rust::Error::other("archive contains an unsafe path"));
        };
        let out_path = dest.join(relative);
        if entry.is_directory() {
            std::fs::create_dir_all(&out_path)?;
            return Ok(true);
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&out_path)?;
        copy_limited(reader, &mut out, &mut left)?;
        Ok(true)
    })
    .map_err(|e| format!("could not extract 7z archive: {e}"))
}

fn safe_relative(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    if path.is_absolute() {
        return None;
    }
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!clean.as_os_str().is_empty()).then_some(clean)
}

/// Setup-creator packs (The Nameless Mod) wrap the real mod folder next to a
/// `Setup.exe` and a copy of the base game's System folder. Installing the
/// wrapper would drop a second game engine into the mod list.
fn wrapped_mod(extracted: &Path) -> Option<PathBuf> {
    fn has_setup(dir: &Path) -> bool {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("setup.exe")
            })
    }
    fn mod_folders(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if path.join("System").is_dir() && path.join("Maps").is_dir() {
                out.push(path);
            } else if depth > 0 {
                mod_folders(&path, depth - 1, out);
            }
        }
    }
    if !has_setup(extracted) {
        return None;
    }
    let mut found = Vec::new();
    mod_folders(extracted, 1, &mut found);
    (found.len() == 1).then(|| found.remove(0))
}

fn find_content_root(extracted: &Path) -> Result<PathBuf, String> {
    if let Some(inner) = wrapped_mod(extracted) {
        return Ok(inner);
    }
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
        0 => {
            let mut seen: Vec<String> = std::fs::read_dir(extracted)
                .map(|d| {
                    d.flatten()
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default();
            seen.sort();
            seen.truncate(12);
            Err(format!(
                "archive has no folder containing a System directory (it holds: {})",
                seen.join(", ")
            ))
        }
        _ => Err("archive contains several mod folders; install it manually".into()),
    }
}

/// Windows alternate-data-stream entries (`name:com.dropbox.attributes`) show
/// up as real files when an archive made on a synced disk is unpacked
/// elsewhere. A ':' cannot be in a Windows file name, so they are junk.
fn remove_stream_leftovers(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let top = dir.parent().is_some() && name.starts_with("$PLUGINSDIR");
        if name.contains(':') || top {
            let _ = if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
        } else if path.is_dir() {
            remove_stream_leftovers(&path);
        }
    }
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(from)
        .map_err(|e| e.to_string())?
        .flatten()
    {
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
    use std::net::TcpListener;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("deusexe-dl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn mod_zip_bytes() -> Vec<u8> {
        let mut buffer = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buffer);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file("TestMod/System/TestMod.u", options).unwrap();
            zip.write_all(b"package").unwrap();
            zip.start_file("TestMod/Textures/Test.utx", options)
                .unwrap();
            zip.write_all(b"texture").unwrap();
            zip.finish().unwrap();
        }
        buffer.into_inner()
    }

    /// Minimal HTTP server for the whole ModDB chain.
    fn serve_moddb() -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let zip = mod_zip_bytes();
        let handle = std::thread::spawn(move || {
            for stream in listener.incoming().take(6) {
                let mut stream = stream.unwrap();
                let mut request = [0u8; 1024];
                let read = stream.read(&mut request).unwrap_or(0);
                let line = String::from_utf8_lossy(&request[..read]);
                let path = line.split_whitespace().nth(1).unwrap_or("/");
                let response: Vec<u8> = if path.starts_with("/downloads/start/7") {
                    let body = r#"<a href="/downloads/mirror/7/1/abc">mirror</a>"#;
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
                        body.len(),
                        body
                    )
                    .into_bytes()
                } else if path.starts_with("/downloads/mirror/") {
                    b"HTTP/1.1 302 Found\r\nLocation: /files/TestMod.zip\r\nContent-Length: 0\r\n\r\n".to_vec()
                } else if path.starts_with("/files/TestMod.zip") {
                    let mut head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: {}\r\n\r\n",
                        zip.len()
                    )
                    .into_bytes();
                    head.extend_from_slice(&zip);
                    head
                } else {
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec()
                };
                let _ = stream.write_all(&response);
            }
        });
        (base, handle)
    }

    #[test]
    fn resolves_mirror_and_installs_end_to_end() {
        let (base, server) = serve_moddb();
        let game = temp("e2e");
        let installed = moddb_install_at(&base, &game, "TestMod", 7, None, |_, _| {}).unwrap();
        assert!(installed.join("System/TestMod.u").is_file());
        assert!(installed.join("Textures/Test.utx").is_file());
        drop(server);
    }

    #[test]
    fn finds_and_deduplicates_start_links() {
        let html = r#"
            <a href="/downloads/start/12345">Download</a>
            <a href="https://www.moddb.com/downloads/start/67890/mirror">Mirror</a>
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
    fn detects_download_formats() {
        assert_eq!(format_for("https://x/Mod.zip?token=1"), Format::Zip);
        assert_eq!(format_for("https://x/Mod.7z"), Format::SevenZip);
        assert_eq!(format_for("https://x/Mod.RAR"), Format::Rar);
        assert_eq!(format_for("https://x/Setup.exe"), Format::Installer);
    }

    #[test]
    fn installs_a_seven_zip_archive() {
        let root = temp("sevenz");
        let source = root.join("source");
        std::fs::create_dir_all(source.join("System")).unwrap();
        std::fs::write(source.join("System/Test7z.u"), b"package").unwrap();
        let archive = root.join("mod.7z");
        sevenz_rust::compress_to_path(&source, &archive).unwrap();

        let game = root.join("game");
        std::fs::create_dir_all(&game).unwrap();
        let installed = install_archive(&game, "SevenZMod", &archive).unwrap();
        assert!(
            installed.join("System/Test7z.u").is_file(),
            "{:?}",
            installed
        );
    }

    #[test]
    fn rejects_zip_slip() {
        let root = temp("slip");
        let archive = root.join("evil.zip");
        {
            let file = File::create(&archive).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("../escape.txt", options).unwrap();
            zip.write_all(b"x").unwrap();
            zip.finish().unwrap();
        }
        let game = root.join("game");
        std::fs::create_dir_all(&game).unwrap();
        let error = install_archive(&game, "Evil", &archive).unwrap_err();
        assert!(error.contains("unsafe"), "{error}");
        assert!(!root.join("escape.txt").exists());
    }

    #[test]
    #[ignore = "downloads ~20 MB from ModDB"]
    fn live_malkavian_install() {
        let game = temp("live-malkavian");
        let installed = moddb_install(&game, "Malkavian Mod", 179060).unwrap();
        let system = installed.join("System");
        let count = std::fs::read_dir(&system).unwrap().count();
        println!(
            "installed {} with {} System files",
            installed.display(),
            count
        );
        assert!(count > 0);
    }

    #[test]
    #[ignore = "downloads ~3.3 GB Revision WIM package from ModDB"]
    fn live_revision_wim() {
        let game = temp("live-revision");
        let installed = moddb_install(&game, "Deus Ex Revision", 91726).unwrap();
        let system = installed.join("System");
        let count = std::fs::read_dir(&system).unwrap().count();
        println!(
            "installed {} with {} System files",
            installed.display(),
            count
        );
        assert!(count > 0);
    }

    #[test]
    #[ignore = "downloads ~2 GB NSIS installer from ModDB"]
    fn live_gmdx_nsis() {
        let game = temp("live-gmdx");
        let installed = moddb_install(&game, "GMDX", 124938).unwrap();
        let system = installed.join("System");
        let count = std::fs::read_dir(&system).unwrap().count();
        println!(
            "installed {} with {} System files",
            installed.display(),
            count
        );
        assert!(count > 0);
    }

    #[test]
    #[ignore = "downloads ~1.1 GB installer from ModDB"]
    fn live_nameless_installer() {
        let game = temp("live-nameless");
        let installed = moddb_install(&game, "Nameless", 257283).unwrap();
        let system = installed.join("System");
        let count = std::fs::read_dir(&system).unwrap().count();
        println!(
            "installed {} with {} System files",
            installed.display(),
            count
        );
        assert!(count > 0);
    }

    #[test]
    fn setup_wrapper_installs_the_inner_mod_folder() {
        let dir = temp("wrapper");
        for sub in ["System", "Mods/TNM2/System", "Mods/TNM2/Maps"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        std::fs::write(dir.join("Setup.exe"), b"x").unwrap();
        assert_eq!(find_content_root(&dir).unwrap(), dir.join("Mods/TNM2"));
        std::fs::remove_file(dir.join("Setup.exe")).unwrap();
        assert_eq!(find_content_root(&dir).unwrap(), dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Installs every catalog entry in turn and reports its layout. Set
    /// `ONLY=id1,id2` to limit it. Needs ~25 GB of transfer for the full set.
    #[test]
    #[ignore = "downloads the whole catalog from ModDB"]
    fn live_all_catalog_mods() {
        let only = std::env::var("ONLY").unwrap_or_default();
        for entry in crate::catalog::MODS {
            if !only.is_empty() && !only.split(',').any(|id| id == entry.id) {
                continue;
            }
            let game = temp(&format!("all-{}", entry.id));
            let folder = crate::catalog::folder_name(entry);
            let start = std::time::Instant::now();
            let result = {
                match entry.download_id {
                    Some(id) => moddb_install_with_progress(
                        &game,
                        &folder,
                        id,
                        entry.overlay.map(|(f, _)| f),
                        |_, _| {},
                    ),
                    None => Err("no download id".into()),
                }
            };
            match result {
                Ok(path) => {
                    let mut top: Vec<String> = std::fs::read_dir(&path)
                        .unwrap()
                        .flatten()
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .collect();
                    top.sort();
                    if let Some(listing) = std::env::var_os("TREE") {
                        let mut all = Vec::new();
                        fn walk(d: &Path, base: &Path, out: &mut Vec<String>) {
                            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                                let p = e.path();
                                if p.is_dir() {
                                    walk(&p, base, out);
                                } else if let Ok(r) = p.strip_prefix(base) {
                                    out.push(r.display().to_string());
                                }
                            }
                        }
                        walk(&path, &path, &mut all);
                        all.sort();
                        let _ = std::fs::write(listing, all.join("\n"));
                    }
                    if std::env::var_os("DUMP").is_some() {
                        for dir in top.iter().filter(|n| path.join(n).is_dir()) {
                            let mut kids: Vec<String> = std::fs::read_dir(path.join(dir))
                                .map(|d| {
                                    d.flatten()
                                        .map(|e| e.file_name().to_string_lossy().into_owned())
                                        .collect()
                                })
                                .unwrap_or_default();
                            kids.sort();
                            kids.truncate(10);
                            println!("  {dir}/: {}", kids.join(", "));
                        }
                    }
                    if std::env::var_os("INIS").is_some() {
                        let mut seen = std::collections::BTreeSet::new();
                        fn scan(
                            d: &Path,
                            base: &Path,
                            seen: &mut std::collections::BTreeSet<String>,
                            depth: u8,
                        ) {
                            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                                let p = e.path();
                                if p.is_dir() {
                                    if depth < 3 {
                                        scan(&p, base, seen, depth + 1);
                                    }
                                    continue;
                                }
                                let name = e.file_name().to_string_lossy().to_lowercase();
                                let rel = p.strip_prefix(base).unwrap().display().to_string();
                                if name.ends_with(".exe")
                                    || name.ends_with(".cmd")
                                    || name.ends_with(".bat")
                                {
                                    seen.insert(format!("EXE {rel}"));
                                }
                                if name.ends_with(".ini") && depth <= 2 {
                                    for l in String::from_utf8_lossy(
                                        &std::fs::read(&p).unwrap_or_default(),
                                    )
                                    .lines()
                                    {
                                        let l = l.trim();
                                        if let Some(v) = l.strip_prefix("Paths=") {
                                            let v = v.replace('/', "\\");
                                            if !v.starts_with("..\\System\\")
                                                && !v.starts_with("..\\Maps\\")
                                                && !v.starts_with("..\\Textures\\")
                                                && !v.starts_with("..\\Sounds\\")
                                                && !v.starts_with("..\\Music\\")
                                            {
                                                seen.insert(format!("PATH {rel}: {l}"));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        scan(&path, &path, &mut seen, 0);
                        for s in seen.iter().take(14) {
                            println!("INFO {} | {s}", entry.id);
                        }
                    }
                    let ok = crate::mods::is_mod_dir(&path);
                    println!(
                        "REPORT {} | {} | mod_dir={ok} | {}s | {}",
                        entry.id,
                        entry.name,
                        start.elapsed().as_secs(),
                        top.join(", ")
                    );
                }
                Err(error) => println!("REPORT {} | {} | ERROR {error}", entry.id, entry.name),
            }
            let _ = std::fs::remove_dir_all(&game);
        }
    }

    #[test]
    #[ignore = "downloads ~1.2 GB installer from ModDB"]
    fn live_nameless_content_update() {
        let game = temp("live-nameless-cu");
        let installed = moddb_install(&game, "Nameless", 298128).unwrap();
        for entry in std::fs::read_dir(&installed).unwrap().flatten() {
            println!("top: {}", entry.file_name().to_string_lossy());
        }
        println!(
            "system files: {}",
            std::fs::read_dir(installed.join("System"))
                .map(|d| d.count())
                .unwrap_or(0)
        );
    }

    #[test]
    #[ignore = "downloads ~487 MB 7z from ModDB"]
    fn live_nihilum_7z() {
        let game = temp("live-nihilum");
        let installed = moddb_install(&game, "Nihilum", 223958).unwrap();
        let system = installed.join("System");
        let count = std::fs::read_dir(&system).unwrap().count();
        println!(
            "installed {} with {} System files",
            installed.display(),
            count
        );
        assert!(count > 0);
    }

    #[test]
    #[ignore = "downloads ~442 MB ZIP from ModDB"]
    fn live_layd_zip() {
        let game = temp("live-layd");
        let installed = moddb_install(&game, "Lay D Denton", 224391).unwrap();
        let system = installed.join("System");
        let count = std::fs::read_dir(&system).unwrap().count();
        println!(
            "installed {} with {} System files",
            installed.display(),
            count
        );
        assert!(count > 0);
    }

    #[test]
    #[ignore = "downloads ~305 MB Inno Setup installer from ModDB"]
    fn live_2027_installer() {
        let game = temp("live-2027");
        let installed = moddb_install(&game, "2027", 36637).unwrap();
        let system = installed.join("System");
        let count = std::fs::read_dir(&system).unwrap().count();
        println!(
            "installed {} with {} System files",
            installed.display(),
            count
        );
        assert!(count > 0);
    }

    #[test]
    #[ignore = "downloads ~68 MB from ModDB"]
    fn live_transcended_rar() {
        let game = temp("live-transcended");
        let installed = moddb_install(&game, "Deus Ex Transcended", 204279).unwrap();
        let system = installed.join("System");
        let count = std::fs::read_dir(&system).unwrap().count();
        println!(
            "installed {} with {} System files",
            installed.display(),
            count
        );
        assert!(count > 0);
    }
}

#[cfg(test)]
mod rss_tests {
    use super::*;
    #[test]
    #[ignore = "network: resolves a ModDB RSS release"]
    fn live_rss_latest() {
        let id = latest_file_id("https://www.moddb.com/mods/augmentique").unwrap();
        println!("augmentique latest file id: {id}");
        assert!(id > 0);
    }

    #[test]
    #[ignore = "network: resolves ModDB RSS releases"]
    fn live_catalog_choices() {
        for page in [
            "https://www.moddb.com/mods/vanilla-madder",
            "https://www.moddb.com/mods/give-me-deus-ex-augmented-edition",
            "https://www.moddb.com/mods/gmdx",
            "https://www.moddb.com/mods/deus-ex-revision",
            "https://www.moddb.com/mods/deus-ex-community-update",
            "https://www.moddb.com/mods/new-vision",
        ] {
            match latest_file_id(page) {
                Ok(id) => println!("{page} -> {id}"),
                Err(error) => println!("{page} -> ERROR {error}"),
            }
        }
    }

    #[test]
    fn copy_limited_stops_at_the_budget() {
        let data = [7u8; 100];
        let mut left = 100;
        let mut out = Vec::new();
        copy_limited(&mut &data[..], &mut out, &mut left).unwrap();
        assert_eq!((out.len(), left), (100, 0));
        let mut left = 99;
        assert!(copy_limited(&mut &data[..], &mut Vec::new(), &mut left).is_err());
    }

    #[test]
    fn overlay_install_keeps_existing_files_and_skips_packaging() {
        let root = std::env::temp_dir().join(format!("deusexe-overlay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let game = root.join("game");
        std::fs::create_dir_all(game.join("System")).unwrap();
        std::fs::write(game.join("System/Core.dll"), b"mine").unwrap();
        let zip_path = root.join("m.zip");
        let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        for (name, data) in [
            ("System/Core.dll", "theirs"),
            ("System/TNM.exe", "exe"),
            ("TNM2/Maps/a.dx", "map"),
            ("Deus Ex Setup Creator Files Backup/x.bat", "junk"),
            ("Setup.exe", "junk"),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let out = install_overlay(&game, "TNM2", &zip_path).unwrap();
        assert!(out.join("Maps/a.dx").is_file());
        assert_eq!(
            std::fs::read(game.join("System/Core.dll")).unwrap(),
            b"mine"
        );
        assert!(game.join("System/TNM.exe").is_file());
        assert!(!game.join("Setup.exe").exists());
        assert!(!game.join("Deus Ex Setup Creator Files Backup").exists());
        assert!(install_overlay(&game, "TNM2", &zip_path).is_err());
        let _ = std::fs::remove_dir_all(root);
    }
}
