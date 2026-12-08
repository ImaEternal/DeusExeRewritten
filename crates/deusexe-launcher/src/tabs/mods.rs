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
                    persist(
                        &self.paths,
                        &self.game_root,
                        &self.config_file_setting,
                        &self.settings,
                        &self.active_engine,
                        self.borderless_ok,
                    )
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
                                            &self.game_root,
                                            &self.config_file_setting,
                                            &self.settings,
                                            &self.active_engine,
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
