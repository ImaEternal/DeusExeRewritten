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
                ui.label(
                    RichText::new("DeusEdix")
                        .font(heading_font(22.0))
                        .color(TEXT),
                );
                match (&exe, cfg!(windows)) {
                    (Some(_), _) => chip(ui, "INSTALLED", GREEN),
                    (None, true) => chip(ui, "NOT INSTALLED", AMBER),
                    (None, false) => chip(ui, "WINDOWS ONLY", DIM),
                }
                if let Some(tag) = &version {
                    chip(ui, tag, CYAN);
                }
                ui.hyperlink_to(
                    RichText::new("GITHUB").font(mono(10.0)),
                    format!("https://github.com/{REPO}"),
                );
            });
            ui.label(
                RichText::new("A map editor for Deus Ex and Revision by Gabby16Bitbox. GPL-3.0, preview releases. It installs for your user and leaves the game's files alone.")
                    .color(DIM)
                    .size(12.0),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for feature in [
                    "FLY THROUGH LEVELS",
                    "PLACE OBJECTS",
                    "DIALOGUE AND CUTSCENES",
                    "BUILD AND PLAY",
                ] {
                    chip(ui, feature, LINE_HI);
                }
            });
        });
        panel(ui, "WORKFLOW", |ui| {
            let (label, state) = if version.is_some() {
                ("Update", ("INSTALLED", GREEN))
            } else {
                ("Install", ("NOT INSTALLED", AMBER))
            };
            step_card(
                ui,
                1,
                label,
                state,
                "Downloads the newest release, verifies it, and opens its own installer.",
                |ui| {
                    ui.horizontal(|ui| {
                        let text = if version.is_some() {
                            "UPDATE"
                        } else {
                            "INSTALL LATEST"
                        };
                        install = ui.add_enabled(!busy, egui::Button::new(text)).clicked();
                        check = ui
                            .add_enabled(!busy, egui::Button::new("CHECK FOR UPDATE"))
                            .clicked();
                    });
                },
            );
            let ready = if exe.is_some() {
                ("READY", GREEN)
            } else {
                ("INSTALL FIRST", DIM)
            };
            step_card(
                ui,
                2,
                "Open the editor",
                ready,
                "Build your map there and test it in the game.",
                |ui| {
                    open = ui
                        .add_enabled(exe.is_some(), egui::Button::new("OPEN EDITOR"))
                        .clicked();
                },
            );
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
