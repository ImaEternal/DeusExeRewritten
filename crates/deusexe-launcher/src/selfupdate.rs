//! Launcher self-update: a quiet check at start, an offer when a newer
//! release exists, and an in-place swap of the exe in its own folder.

use crate::*;
use deusexe_modkit::{github::Asset, update};
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub(crate) struct State {
    rx: Option<Receiver<(String, Asset)>>,
    offer: Option<(String, Asset)>,
    /// The exe to start again once the update job succeeds.
    restart: Option<PathBuf>,
}

impl State {
    /// Clears what the last update left behind, then checks GitHub on a
    /// thread. A failed check (offline, rate limit) is silent.
    pub(crate) fn start() -> Self {
        if let Ok(exe) = std::env::current_exe() {
            update::clean_old(&exe);
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            if let Ok(Some(found)) = update::check(env!("CARGO_PKG_VERSION")) {
                let _ = tx.send(found);
            }
        });
        Self {
            rx: Some(rx),
            ..Self::default()
        }
    }
}

impl App {
    pub(crate) fn update_ui(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.upd.rx
            && let Ok(found) = rx.try_recv()
        {
            self.upd.offer = Some(found);
            self.upd.rx = None;
        }
        let Some((tag, asset)) = self.upd.offer.clone() else {
            return;
        };
        let mut close = false;
        egui::Window::new("Update available")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!(
                    "Deus Exe {tag} is out (you have v{}).",
                    env!("CARGO_PKG_VERSION")
                ));
                ui.horizontal(|ui| {
                    if ui.button("UPDATE NOW").clicked() {
                        close = true;
                        self.install_update(tag.clone(), asset.clone());
                    }
                    if ui.button("LATER").clicked() {
                        close = true;
                    }
                });
            });
        if close {
            self.upd.offer = None;
        }
    }

    fn install_update(&mut self, tag: String, asset: Asset) {
        // Taken before the swap: Windows reports the renamed file's new name afterwards.
        let Ok(target) = std::env::current_exe() else {
            self.error = Some("Could not find the launcher to update.".into());
            return;
        };
        self.upd.restart = Some(if cfg!(windows) {
            update::windows_temp_installer()
        } else {
            target.clone()
        });
        self.start_job("Updating the launcher…", move |tx| {
            update::install(&target, &asset, |done, total| {
                if total > 0 {
                    let _ = tx.send(job::JobMsg::Progress(done as f32 / total as f32));
                }
            })
            .map(|()| format!("Updated to {tag}. Restarting…"))
        });
    }

    /// After a finished job: if it was the update, start the new launcher (or
    /// the downloaded Windows installer) and quit this process.
    pub(crate) fn restart_after_update(&mut self, succeeded: bool) {
        let Some(exe) = self.upd.restart.take() else {
            return;
        };
        if !succeeded {
            return;
        }
        let mut cmd = std::process::Command::new(&exe);
        if !cfg!(windows) {
            cmd.args(std::env::args().skip(1));
        }
        if cmd
            .current_dir(exe.parent().unwrap_or(std::path::Path::new(".")))
            .spawn()
            .is_ok()
        {
            std::process::exit(0);
        }
    }
}
