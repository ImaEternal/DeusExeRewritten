//! A text field with a native Browse button (Win32 dialog on Windows, the
//! desktop portal elsewhere). The dialog runs on its own thread so the UI
//! keeps painting; the pick lands in the field on a later frame.

use crate::*;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
pub(crate) enum Pick {
    Folder,
    /// A file, filtered to these extensions (empty means any).
    File(&'static [&'static str]),
}

type Slot = Arc<Mutex<Option<String>>>;

/// Draws `[ text field ][ BROWSE ]` and returns whether the text changed.
pub(crate) fn path_field(
    ui: &mut Ui,
    id: &str,
    text: &mut String,
    hint: &str,
    pick: Pick,
    width: f32,
) -> bool {
    let key = egui::Id::new(("pick", id));
    let slot: Slot = ui
        .ctx()
        .data_mut(|d| d.get_temp_mut_or_insert_with(key, Slot::default).clone());
    let mut changed = false;
    if let Some(path) = slot.lock().ok().and_then(|mut s| s.take()) {
        *text = path;
        changed = true;
    }
    let browse = 84.0;
    changed |= ui
        .add(
            egui::TextEdit::singleline(text)
                .desired_width((width - browse - ui.spacing().item_spacing.x).max(80.0))
                .hint_text(hint),
        )
        .on_hover_text(text.as_str())
        .changed();
    if ui
        .add_sized([browse, 24.0], egui::Button::new("BROWSE"))
        .on_hover_text("Choose with the file browser")
        .clicked()
    {
        let ctx = ui.ctx().clone();
        let start = PathBuf::from(text.trim());
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new();
            let dir = if start.is_dir() {
                Some(start.clone())
            } else {
                start.parent().map(Path::to_path_buf)
            };
            if let Some(dir) = dir.filter(|d| d.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            let chosen = match pick {
                Pick::Folder => dialog.pick_folder(),
                Pick::File(exts) => {
                    if !exts.is_empty() {
                        dialog = dialog.add_filter("Files", exts);
                    }
                    dialog.pick_file()
                }
            };
            if let (Some(path), Ok(mut slot)) = (chosen, slot.lock()) {
                *slot = Some(path.display().to_string());
            }
            ctx.request_repaint();
        });
    }
    changed
}
