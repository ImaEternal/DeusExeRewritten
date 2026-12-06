//! Archives that hold loose game files instead of a ready mod folder (a pack
//! of maps, a replacement `DeusEx.u`). They are sorted into the folders Deus
//! Ex expects, so the result is a normal mod folder.

use std::fs;
use std::path::{Path, PathBuf};

fn folder_for(ext: &str) -> Option<&'static str> {
    match ext {
        "dx" | "dxs" => Some("Maps"),
        "u" | "int" | "ini" | "dll" | "fra" | "deu" | "esp" | "ita" | "det" | "est" | "itt" => {
            Some("System")
        }
        "utx" => Some("Textures"),
        "uax" => Some("Sounds"),
        "umx" => Some("Music"),
        _ => None,
    }
}

fn collect(dir: &Path, skip: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path == skip {
            continue;
        }
        if path.is_dir() {
            if depth < 6 {
                collect(&path, skip, out, depth + 1);
            }
        } else {
            out.push(path);
        }
    }
}

/// Sorts every recognised game file under `source` into `dest/<Folder>/` and
/// returns `dest`, or `None` when there is nothing recognisable.
pub fn organize_flat(source: &Path, dest: &Path) -> Result<Option<PathBuf>, String> {
    let mut files = Vec::new();
    collect(source, dest, &mut files, 0);
    let mut moved = 0;
    for file in files {
        let ext = file
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let (Some(folder), Some(name)) = (folder_for(&ext), file.file_name()) else {
            continue;
        };
        let target_dir = dest.join(folder);
        fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;
        let target = target_dir.join(name);
        if fs::rename(&file, &target).is_err() {
            fs::copy(&file, &target).map_err(|e| e.to_string())?;
        }
        moved += 1;
    }
    Ok((moved > 0).then_some(dest.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loose_files_are_sorted_into_game_folders() {
        let root = std::env::temp_dir().join(format!("deusexe-layout-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let src = root.join("src/Pack");
        fs::create_dir_all(&src).unwrap();
        for name in ["50_Map.DX", "Mod.u", "Mod.int", "Tex.utx", "readme.txt"] {
            fs::write(src.join(name), b"x").unwrap();
        }
        let out = organize_flat(&root.join("src"), &root.join("out"))
            .unwrap()
            .unwrap();
        assert!(out.join("Maps/50_Map.DX").is_file());
        assert!(out.join("System/Mod.u").is_file() && out.join("System/Mod.int").is_file());
        assert!(out.join("Textures/Tex.utx").is_file());
        assert!(!out.join("readme.txt").exists());
        assert!(
            organize_flat(&root.join("empty"), &root.join("o2"))
                .unwrap()
                .is_none()
        );
        let _ = fs::remove_dir_all(&root);
    }
}
