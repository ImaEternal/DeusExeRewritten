//! dgVoodoo2: draws the game's DirectX 7/8/9 renderers through Direct3D 11 or
//! 12 and takes over full-screen scaling. Installed into the game's System
//! folder reversibly, like a patch.

use crate::{github, patch};
use std::fs;
use std::path::{Path, PathBuf};

pub const REPO: &str = "dege-diosg/dgVoodoo2";
/// The 32-bit DLLs the game's renderers load.
const DLLS: [&str; 4] = ["D3D8.dll", "D3D9.dll", "D3DImm.dll", "DDraw.dll"];

pub fn asset_ok(name: &str) -> bool {
    name.starts_with("dgVoodoo2_")
        && name.ends_with(".zip")
        && !name.contains("_dbg")
        && !name.contains("_dev64")
}

/// Output APIs dgVoodoo accepts, with a label for each.
pub const OUTPUTS: [(&str, &str); 6] = [
    ("bestavailable", "Best available"),
    ("d3d11_fl10_0", "DirectX 11 (feature level 10)"),
    ("d3d11_fl11_0", "DirectX 11 (feature level 11)"),
    ("d3d12_fl11_0", "DirectX 12 (feature level 11)"),
    ("d3d12_fl12_0", "DirectX 12 (feature level 12)"),
    ("d3d11warp", "DirectX 11 software (WARP)"),
];

pub const SCALINGS: [(&str, &str); 4] = [
    ("unspecified", "Default"),
    ("stretched_ar", "Fill screen, keep shape"),
    ("centered_ar", "Centered, keep shape"),
    ("stretched", "Stretch"),
];

/// Sets `key = value` inside `section`, adding the key when it is missing.
pub fn set_conf(text: &str, section: &str, key: &str, value: &str) -> String {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let header = format!("[{section}]");
    let mut out: Vec<String> = Vec::new();
    let (mut inside, mut done) = (false, false);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if inside && !done {
                out.push(format!("{key} = {value}"));
                done = true;
            }
            inside = trimmed.eq_ignore_ascii_case(&header);
        } else if inside
            && !done
            && trimmed
                .split('=')
                .next()
                .is_some_and(|k| k.trim().eq_ignore_ascii_case(key))
            && !trimmed.starts_with(';')
        {
            out.push(format!("{key} = {value}"));
            done = true;
            continue;
        }
        out.push(line.to_owned());
    }
    if !done {
        if !inside {
            out.push(header);
        }
        out.push(format!("{key} = {value}"));
    }
    out.join(eol) + eol
}

pub fn conf_path(system: &Path) -> PathBuf {
    system.join("dgVoodoo.conf")
}

pub fn installed_tag(dir: &Path, system: &Path) -> Option<String> {
    conf_path(system)
        .is_file()
        .then(|| crate::tool::read_version(dir))?
}

/// Rewrites the output API and scaling in the installed config.
pub fn apply(system: &Path, output: &str, scaling: &str) -> Result<(), String> {
    if !OUTPUTS.iter().any(|(k, _)| *k == output) || !SCALINGS.iter().any(|(k, _)| *k == scaling) {
        return Err("unknown dgVoodoo option".into());
    }
    let path = conf_path(system);
    let text = fs::read_to_string(&path).map_err(|e| format!("no dgVoodoo.conf: {e}"))?;
    let text = set_conf(&text, "General", "OutputAPI", output);
    let text = set_conf(&text, "General", "ScalingMode", scaling);
    let text = set_conf(&text, "General", "FullScreenMode", "true");
    // The logo dgVoodoo draws in the bottom-right corner.
    let text = set_conf(&text, "DirectX", "dgVoodooWatermark", "false");
    let text = set_conf(&text, "Glide", "3DfxWatermark", "false");
    fs::write(&path, text).map_err(|e| e.to_string())
}

/// Downloads the newest dgVoodoo2 and puts its x86 DLLs and config into System.
pub fn install_latest(
    dir: &Path,
    system: &Path,
    output: &str,
    scaling: &str,
    progress: impl FnMut(u64, u64),
) -> Result<String, String> {
    let (release, asset) = github::latest_with_asset(REPO, false, &asset_ok)?;
    if !github::trusted_url(&asset.url) {
        return Err("the download is not hosted on GitHub; refusing it".into());
    }
    let backup = dir.join("backup");
    // Undo a previous install first so the backup always holds the game's own files.
    if backup.exists() {
        patch::uninstall(system, &backup)?;
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let zip_path = dir.join("download.zip");
    crate::download::download_with_progress(&asset.url, &zip_path, progress)?;
    let stage = dir.join("stage");
    let _ = fs::remove_dir_all(&stage);
    let result = (|| -> Result<(), String> {
        fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
        let file = fs::File::open(&zip_path).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        let mut got = 0;
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
            let name = entry.name().replace('\\', "/");
            let target = if let Some(file) = name.strip_prefix("MS/x86/")
                && DLLS.contains(&file)
            {
                got += 1;
                Some(file.to_owned())
            } else if name == "dgVoodoo.conf" {
                Some(name)
            } else {
                None
            };
            if let Some(target) = target {
                let mut out = fs::File::create(stage.join(target)).map_err(|e| e.to_string())?;
                crate::download::copy_limited(&mut entry, &mut out, &mut 64_000_000)
                    .map_err(|e| e.to_string())?;
            }
        }
        if got != DLLS.len() || !stage.join("dgVoodoo.conf").is_file() {
            return Err("the dgVoodoo2 package has an unexpected layout".into());
        }
        patch::install_dir(&stage, system, &backup, &release.tag)?;
        crate::tool::write_version(dir, &release.tag)?;
        apply(system, output, scaling)
    })();
    let _ = fs::remove_dir_all(&stage);
    let _ = fs::remove_file(&zip_path);
    result.map(|()| release.tag)
}

/// Removes dgVoodoo2 and restores any game files it replaced.
pub fn uninstall(dir: &Path, system: &Path) -> Result<(), String> {
    let backup = dir.join("backup");
    if backup.exists() {
        patch::uninstall(system, &backup)?;
    }
    let _ = fs::remove_file(dir.join("version.txt"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_keys_are_set_in_their_own_section() {
        let text = "[General]\r\n; OutputAPI: x\r\nOutputAPI = bestavailable\r\nScalingMode = unspecified\r\n[Glide]\r\nResolution = unforced\r\n";
        let out = set_conf(text, "General", "OutputAPI", "d3d12_fl12_0");
        assert!(out.contains("OutputAPI = d3d12_fl12_0\r\n"));
        assert!(out.contains("; OutputAPI: x"));
        assert!(out.contains("[Glide]\r\nResolution = unforced"));
        let added = set_conf(&out, "General", "FullScreenMode", "true");
        assert!(added.find("FullScreenMode").unwrap() < added.find("[Glide]").unwrap());
    }

    #[test]
    fn asset_filter_takes_the_plain_package() {
        assert!(asset_ok("dgVoodoo2_87_6.zip"));
        assert!(!asset_ok("dgVoodoo2_87_6_dbg.zip"));
        assert!(!asset_ok("dgVoodoo2_87_6_dev64.zip"));
        assert!(!asset_ok("WinMM.zip"));
    }

    #[test]
    #[ignore = "network: installs the real dgVoodoo2 into a temp System folder"]
    fn live_install_and_remove() {
        let root = std::env::temp_dir().join(format!("deusexe-dgv-{}", std::process::id()));
        let system = root.join("System");
        fs::create_dir_all(&system).unwrap();
        fs::write(system.join("D3D9.dll"), b"original").unwrap();
        let dir = root.join("tool");
        let tag = install_latest(&dir, &system, "d3d12_fl12_0", "stretched_ar", |_, _| {}).unwrap();
        let conf = fs::read_to_string(conf_path(&system)).unwrap();
        println!("DGV {tag}");
        assert!(
            conf.contains("OutputAPI = d3d12_fl12_0")
                && conf.contains("ScalingMode = stretched_ar")
        );
        assert_ne!(fs::read(system.join("D3D9.dll")).unwrap(), b"original");
        uninstall(&dir, &system).unwrap();
        assert_eq!(fs::read(system.join("D3D9.dll")).unwrap(), b"original");
        assert!(!conf_path(&system).exists());
        let _ = fs::remove_dir_all(root);
    }
}
