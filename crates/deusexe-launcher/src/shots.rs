//! Screenshots the game and engines leave behind, found and shown as a gallery.
//! Thumbnails decode a couple per frame so the window never stalls on a big BMP.

use crate::*;
use std::collections::HashMap;

const THUMB: u32 = 224;
const KEEP: usize = 48;

#[derive(Default)]
pub(crate) struct ShotsState {
    pub files: Vec<PathBuf>,
    pub thumbs: HashMap<PathBuf, Option<TextureHandle>>,
    pub open: Option<PathBuf>,
    pub full: Option<TextureHandle>,
    pub scanned: bool,
}

/// `Shot0001.bmp`, `shot_12.png` and friends, in any letter case.
pub(crate) fn is_shot(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    name.starts_with("shot") && matches!(ext.as_str(), "bmp" | "png" | "jpg" | "jpeg")
}

/// Newest first, de-duplicated across the folders given.
pub(crate) fn scan(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && is_shot(&path) && !found.iter().any(|(_, p)| *p == path) {
                let when = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                found.push((when, path));
            }
        }
    }
    found.sort_by_key(|(when, _)| std::cmp::Reverse(*when));
    found.into_iter().map(|(_, p)| p).collect()
}

/// Decodes `path`, shrunk to fit `limit` pixels on its long side.
pub(crate) fn load(path: &Path, limit: u32) -> Option<egui::ColorImage> {
    let image = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let image = if image.width().max(image.height()) > limit {
        image.thumbnail(limit, limit)
    } else {
        image
    };
    let rgba = image.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

impl App {
    /// Folders to look in: the game, its Screenshots, the user's, and engines.
    pub(crate) fn shot_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = vec![
            self.paths.system_dir.clone(),
            self.game_root.join("Screenshots"),
            self.game_root.join("System").join("Screenshots"),
        ];
        if let Some(install) = &self.install {
            dirs.push(install.documents_dir.join("Screenshots"));
        }
        for state in self.engine_states.values().flatten() {
            dirs.push(state.dir.join("Screenshots"));
            dirs.push(state.dir.clone());
        }
        dirs.sort();
        dirs.dedup();
        dirs
    }

    pub(crate) fn rescan_shots(&mut self) {
        self.shots.files = scan(&self.shot_dirs());
        let keep: Vec<PathBuf> = self.shots.files.iter().take(KEEP).cloned().collect();
        self.shots.thumbs.retain(|path, _| keep.contains(path));
        self.shots.scanned = true;
    }

    /// Decodes up to `budget` missing thumbnails among the first `KEEP`.
    pub(crate) fn load_thumbs(&mut self, ctx: &egui::Context, budget: usize) {
        let todo: Vec<PathBuf> = self
            .shots
            .files
            .iter()
            .take(KEEP)
            .filter(|p| !self.shots.thumbs.contains_key(*p))
            .take(budget)
            .cloned()
            .collect();
        for path in todo {
            let texture = load(&path, THUMB).map(|image| {
                ctx.load_texture(path.to_string_lossy(), image, TextureOptions::LINEAR)
            });
            self.shots.thumbs.insert(path, texture);
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_shot_files_in_any_case() {
        assert!(is_shot(Path::new("C:/Games/System/Shot0001.bmp")));
        assert!(is_shot(Path::new("shot_12.PNG")));
        assert!(!is_shot(Path::new("Shot.txt")) && !is_shot(Path::new("Banner.png")));
    }

    #[test]
    fn scan_finds_decodes_and_orders_shots() {
        let dir = std::env::temp_dir().join(format!("deusexe-shots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("Shot0001.png");
        image::RgbaImage::from_pixel(8, 4, image::Rgba([10, 20, 30, 255]))
            .save(&png)
            .unwrap();
        let bmp = dir.join("Shot0002.bmp");
        image::RgbImage::from_pixel(600, 300, image::Rgb([1, 2, 3]))
            .save(&bmp)
            .unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let found = scan(&[dir.clone(), dir.clone()]);
        assert_eq!(found.len(), 2);
        assert_eq!(load(&bmp, 100).unwrap().size, [100, 50]);
        assert_eq!(load(&png, 100).unwrap().size, [8, 4]);
        assert!(load(&dir.join("notes.txt"), 100).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
