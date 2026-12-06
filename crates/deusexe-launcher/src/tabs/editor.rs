use crate::*;
use deusexe_modkit::tool;

const REPO: &str = "Gabby16Bitbox/DeusEdix";

fn is_installer(name: &str) -> bool {
    name.starts_with("DeusEdix-Setup-") && name.ends_with(".exe")
}

impl App {
    fn editor_dir(&self) -> PathBuf {
        self.engines_root.with_file_name("tools").join("deusedix")
    }

    /// Where DeusEdix's own installer puts the editor (per-user, no admin).
    fn editor_exe(&self) -> Option<PathBuf> {
        let base = std::env::var_os("LOCALAPPDATA")?;
        let exe = PathBuf::from(base).join("Programs/DeusEdix/DeusEdix.exe");
        exe.is_file().then_some(exe)
    }

    fn install_editor(&mut self) {
        let dir = self.editor_dir();
        self.start_job("Downloading DeusEdix…", move |tx| {
            let tx = tx.clone();
            let mut last = u32::MAX;
            let got = tool::download_installer(&dir, REPO, &is_installer, move |read, total| {
                if let Some(percent) = (read * 100).checked_div(total)
                    && percent as u32 != last
                {
                    last = percent as u32;
                    let _ = tx.send(JobMsg::Progress(read as f32 / total as f32));
                }
            })?;
            tool::write_version(&dir, &got.tag)?;
            #[cfg(windows)]
            {
                std::process::Command::new(&got.installer)
                    .spawn()
                    .map_err(|e| format!("could not start the installer: {e}"))?;
                Ok(format!(
                    "DeusEdix {} downloaded and verified. Its installer is open; finish it there.",
                    got.tag
                ))
            }
            #[cfg(not(windows))]
            Ok(format!(
                "DeusEdix {} downloaded and verified to {}. It runs on Windows.",
                got.tag,
                got.installer.display()
            ))
        });
    }

    fn check_editor(&mut self) {
        let have = tool::read_version(&self.editor_dir());
        self.start_job("Checking DeusEdix releases…", move |_| {
            let latest = tool::latest_tag(REPO, &is_installer)?;
            Ok(match have {
                Some(have) if have == latest => format!("DeusEdix {latest} is the newest."),
                Some(have) => format!("DeusEdix {latest} is out; you have {have}. Press UPDATE."),
                None => format!("DeusEdix {latest} is the newest. Press INSTALL."),
            })
        });
    }

    pub(crate) fn editor_ui(&mut self, ui: &mut Ui) {
        let busy = self.job.is_some();
        let version = tool::read_version(&self.editor_dir());
        let exe = self.editor_exe();
        let (mut install, mut check, mut open) = (false, false, false);
        panel(ui, "MAP EDITOR", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("DeusEdix").color(TEXT).size(15.0).strong());
                ui.hyperlink_to(
                    RichText::new("GITHUB").font(mono(10.0)),
                    format!("https://github.com/{REPO}"),
                );
                if let Some(tag) = &version {
                    ui.label(
                        RichText::new(format!("installed {tag}"))
                            .font(mono(10.0))
                            .color(CYAN),
                    );
                }
            });
            ui.label(
                RichText::new("A map editor for Deus Ex and Revision by Gabby16Bitbox. Fly through a level, place objects, write dialogue and cutscenes, then build and play. GPL-3.0, preview releases. Windows only; it installs for your user and leaves the game's files alone.")
                    .color(DIM)
                    .size(12.0),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = if version.is_some() {
                    "UPDATE"
                } else {
                    "INSTALL LATEST"
                };
                install = ui.add_enabled(!busy, egui::Button::new(label)).clicked();
                check = ui
                    .add_enabled(!busy, egui::Button::new("CHECK FOR UPDATE"))
                    .clicked();
                open = ui
                    .add_enabled(exe.is_some(), egui::Button::new("OPEN EDITOR"))
                    .clicked();
            });
        });
        if install {
            self.install_editor();
        }
        if check {
            self.check_editor();
        }
        if open
            && let Some(exe) = exe
            && let Err(error) = std::process::Command::new(&exe).spawn()
        {
            self.error = Some(format!("Could not start DeusEdix: {error}"));
        }
    }
}
