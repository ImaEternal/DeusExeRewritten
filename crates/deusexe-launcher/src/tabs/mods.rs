use crate::*;

impl App {
    pub(crate) fn mods_ui(&mut self, ui: &mut Ui) {
        panel(ui, "INSTALLED MODS", |ui| {
            ui.label(
                RichText::new("The active mod is passed as -gamename when the game starts.")
                    .color(DIM)
                    .size(12.0),
            );
            ui.add_space(8.0);
            let mut use_mod: Option<String> = None;
            let mut remove_mod: Option<String> = None;
            let mut run_exe: Option<PathBuf> = None;

            let mut handle = |name: &str, action: Option<CardAction>| match action {
                Some(CardAction::Use) => use_mod = Some(name.to_owned()),
                Some(CardAction::Remove) => remove_mod = Some(name.to_owned()),
                Some(CardAction::Run(path)) => run_exe = Some(path),
                None => {}
            };
            let base = ModCard {
                name: "Base game",
                detail: "Original campaign",
                active: self.settings.active_mod.is_empty(),
                removable: false,
                exe: None,
            };
            handle("", mod_card(ui, base));
            for (installed, exe) in self.mods.iter().zip(&self.mod_exes) {
                let card = ModCard {
                    name: &installed.name,
                    detail: &installed.path.display().to_string(),
                    active: self
                        .settings
                        .active_mod
                        .eq_ignore_ascii_case(&installed.name),
                    removable: true,
                    exe: exe.as_deref(),
                };
                handle(&installed.name, mod_card(ui, card));
            }

            if let Some(path) = run_exe {
                match std::process::Command::new(&path)
                    .current_dir(path.parent().unwrap_or(&self.game_root))
                    .spawn()
                {
                    Ok(_) => self.notice = Some(format!("Started {}.", path.display())),
                    Err(error) => self.error = Some(format!("Could not start mod: {error}")),
                }
            }
            if let Some(name) = use_mod {
                self.settings.active_mod = name.clone();
                if let Err(error) = {
                    self.sync_mode();
                    persist(&self.paths, &self.settings, self.borderless_ok)
                } {
                    self.error = Some(format!("Could not save active mod: {error}"));
                } else {
                    self.notice = Some(if name.is_empty() {
                        "Base game selected.".into()
                    } else {
                        format!("Active mod: {name}")
                    });
                }
            }
            if let Some(name) = remove_mod {
                self.pending_remove = Some(name);
            }
        });

        panel(ui, "INSTALL FROM ARCHIVE", |ui| {
            ui.label(
                RichText::new("Point this at a ZIP, 7z, RAR or installer you already have.")
                    .color(DIM)
                    .size(12.0),
            );
            row(ui, "Folder name", |ui| {
                ui.text_edit_singleline(&mut self.archive_name);
            });
            row(ui, "Archive path", |ui| {
                let width = ui.available_width() - 4.0;
                path_field(
                    ui,
                    "archive",
                    &mut self.archive_path,
                    "a .zip, .7z, .rar or installer",
                    Pick::File(&["zip", "7z", "rar", "exe"]),
                    width,
                );
            });
            let idle = self.job.is_none();
            if ui
                .add_enabled(idle, egui::Button::new("INSTALL ARCHIVE"))
                .clicked()
            {
                let game_root = self.game_root.clone();
                let name = self.archive_name.trim().to_owned();
                let archive = PathBuf::from(self.archive_path.trim());
                if name.is_empty() || !archive.is_file() {
                    self.error = Some("Enter a folder name and an existing archive path.".into());
                } else {
                    self.start_job(format!("Installing {name}…"), move |_| {
                        download::install_archive(&game_root, &name, &archive)
                            .map(|path| format!("Installed {name} into {}.", path.display()))
                    });
                }
            }
        });

        #[cfg(windows)]
        panel(ui, "REQUIRED RUNTIME", |ui| {
            ui.label(
                RichText::new(
                    "The Nameless Mod's DXOgg music library needs the 32-bit Visual C++ 2012 runtime. \
                     Its own installer would add it; unpacking it here does not. Installing over an existing copy is harmless.",
                )
                .color(DIM)
                .size(12.0),
            );
            ui.add_space(4.0);
            if ui
                .add_enabled(
                    self.job.is_none(),
                    egui::Button::new("INSTALL VISUAL C++ 2012 RUNTIME (X86)"),
                )
                .clicked()
            {
                self.start_job("Installing Visual C++ 2012…", |tx| {
                    install_vc_runtimes(tx)
                });
            }
        });

        if let Some(name) = self.pending_remove.clone() {
            egui::Window::new("Remove mod?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(format!("Delete '{name}' and all its files?"));
                    ui.horizontal(|ui| {
                        if ui.button("DELETE").clicked() {
                            match modkit::remove(&self.game_root, &name) {
                                Ok(_) => {
                                    if self.settings.active_mod.eq_ignore_ascii_case(&name) {
                                        self.settings.active_mod.clear();
                                        let _ = persist(
                                            &self.paths,
                                            &self.settings,
                                            self.borderless_ok,
                                        );
                                    }
                                    self.refresh_mods();
                                    self.notice = Some(format!("Removed '{name}'."));
                                }
                                Err(error) => self.error = Some(error),
                            }
                            self.pending_remove = None;
                        }
                        if ui.button("CANCEL").clicked() {
                            self.pending_remove = None;
                        }
                    });
                });
        }
    }
}

/// Microsoft's 32-bit Visual C++ 2012 Update 4 redistributable (the Nameless Mod's DXOgg.dll imports MSVCR110.dll),
/// pinned by SHA-256.
#[cfg(windows)]
const VC_RUNTIMES: [(&str, &str, &str, &str); 1] = [(
    "Visual C++ 2012",
    "https://download.microsoft.com/download/1/6/B/16B06F60-3B20-4FF2-B699-5E9B7962F9AE/VSU_4/vcredist_x86.exe",
    "b924ad8062eaf4e70437c8be50fa612162795ff0839479546ce907ffa8d6e386",
    "/q /norestart",
)];

/// Downloads each runtime, checks its hash, and runs it elevated (Windows asks for permission once per installer).
#[cfg(windows)]
fn install_vc_runtimes(tx: &std::sync::mpsc::Sender<JobMsg>) -> Result<String, String> {
    let dir = std::env::temp_dir().join("deusexe-vcredist");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut reboot = false;
    for (i, (name, url, sha, args)) in VC_RUNTIMES.iter().enumerate() {
        let file = dir.join(format!("vc{i}.exe"));
        download::download_with_progress(url, &file, |done, total| {
            if total > 0 {
                let _ = tx.send(JobMsg::Progress(
                    (i as f32 + done as f32 / total as f32) / VC_RUNTIMES.len() as f32,
                ));
            }
        })?;
        if deusexe_modkit::tool::sha256_of(&file)? != *sha {
            let _ = std::fs::remove_file(&file);
            return Err(format!(
                "{name}: the download does not match its pinned checksum; deleted."
            ));
        }
        let script = format!(
            "(Start-Process -FilePath '{}' -ArgumentList '{}' -Verb RunAs -Wait -PassThru).ExitCode",
            file.display(),
            args
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .map_err(|e| format!("{name}: could not start the installer: {e}"))?;
        let _ = std::fs::remove_file(&file);
        // 0 = installed, 1638 = a newer one is already there, 3010 = installed, restart needed.
        match String::from_utf8_lossy(&out.stdout).trim() {
            "0" | "1638" => {}
            "3010" => reboot = true,
            other => {
                return Err(format!(
                    "{name}: the installer did not finish (exit code '{other}'). Was the permission prompt declined?"
                ));
            }
        }
    }
    Ok(if reboot {
        "Visual C++ 2012 installed. Restart Windows before launching the Nameless Mod.".into()
    } else {
        "Visual C++ 2012 installed. Try the Nameless Mod again.".into()
    })
}
