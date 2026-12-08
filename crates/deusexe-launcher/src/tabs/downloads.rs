use crate::*;

impl App {
    pub(crate) fn downloads_ui(&mut self, ui: &mut Ui) {
        let mut activate: Option<String> = None;
        let mut install: Option<&'static catalog::ModEntry> = None;
        panel(ui, "POPULAR MODS", |ui| {
            ui.label(
                RichText::new(
                    "Downloads ModDB mirrors, extracts ZIP/7z/RAR/Inno/NSIS/WIM and installs into the game folder.",
                )
                .color(DIM)
                .size(12.0),
            );
            ui.add_space(6.0);
            let names: Vec<String> = self.mods.iter().map(|m| m.name.clone()).collect();
            egui::ScrollArea::vertical()
                .max_height(520.0)
                .show(ui, |ui| {
                    for category in catalog::Category::ALL {
                        if !catalog::MODS.iter().any(|entry| entry.category == category) {
                            continue;
                        }
                        ui.add_space(14.0);
                        ui.label(
                            RichText::new(category.title())
                                .color(AMBER)
                                .size(10.0)
                                .strong(),
                        );
                        ui.separator();
                        for entry in catalog::MODS
                            .iter()
                            .filter(|entry| entry.category == category)
                        {
                            let installed = catalog::installed_name(entry, &names);
                            ui.add_space(4.0);
                            egui::Frame::new()
                                .fill(PANEL_2)
                                .stroke(Stroke::new(1.0f32, LINE))
                                .inner_margin(egui::Margin::same(12))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(entry.name).strong().size(15.0));
                                            ui.label(
                                                RichText::new(entry.blurb).color(DIM).size(12.0),
                                            );
                                            ui.label(
                                                RichText::new(entry.note)
                                                    .color(DIM)
                                                    .size(9.0)
                                                    .strong(),
                                            );
                                            if self.active_engine != engines::ORIGINAL {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "not verified with {}; made for the original engine",
                                                        engines::display_name(&self.active_engine)
                                                    ))
                                                    .font(mono(10.0))
                                                    .color(AMBER),
                                                );
                                            }
                                        });
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if let Some(installed) = &installed {
                                                    if self
                                                        .settings
                                                        .active_mod
                                                        .eq_ignore_ascii_case(installed)
                                                    {
                                                        ui.label(
                                                            RichText::new("ACTIVE")
                                                                .color(GREEN)
                                                                .size(10.0),
                                                        );
                                                    } else if ui.button("ACTIVATE").clicked() {
                                                        activate = Some(installed.clone());
                                                    }
                                                } else if entry.automatic {
                                                    let idle = self.job.is_none();
                                                    if ui
                                                        .add_enabled(
                                                            idle,
                                                            egui::Button::new("INSTALL"),
                                                        )
                                                        .clicked()
                                                    {
                                                        install = Some(entry);
                                                    }
                                                } else if let Some(app) = entry.steam_app {
                                                    if ui.button("INSTALL VIA STEAM").clicked() {
                                                        ui.ctx().open_url(egui::OpenUrl::new_tab(
                                                            format!("steam://install/{app}"),
                                                        ));
                                                    }
                                                    ui.hyperlink_to(
                                                        "STEAM",
                                                        format!("https://store.steampowered.com/app/{app}"),
                                                    );
                                                } else {
                                                    ui.label(
                                                        RichText::new("MANUAL")
                                                            .color(DIM)
                                                            .size(10.0),
                                                    );
                                                }
                                                ui.hyperlink_to(
                                                    if entry.page.contains("moddb.com") {
                                                        "MODDB"
                                                    } else {
                                                        "PAGE"
                                                    },
                                                    entry.page,
                                                );
                                            },
                                        );
                                    });
                                });
                        }
                    }
                });
        });
        if let Some(entry) = install {
            self.pending = Some(Pending::Mod(entry));
        }
        if let Some(name) = activate {
            self.settings.active_mod = name.clone();
            self.sync_mode();
            match persist(
                &self.paths,
                &self.game_root,
                &self.config_file_setting,
                &self.settings,
                &self.active_engine,
                self.borderless_ok,
            ) {
                Ok(()) => self.notice = Some(format!("Active mod: {name}")),
                Err(error) => self.error = Some(format!("Could not save active mod: {error}")),
            }
        }
    }

    pub(crate) fn install_catalog_entry(&mut self, entry: &'static catalog::ModEntry) {
        let game_root = self.game_root.clone();
        let folder = catalog::folder_name(entry);
        let with_runtimes = self.install_runtimes && crate::tabs::runtimes::offer_for(entry.id);
        self.start_job(format!("Installing {}…", entry.name), move |tx| {
            // Curated ids are verified stable releases; resolve RSS only when
            // the catalog has no id.
            let file_id = match entry.download_id {
                Some(id) => id,
                None => download::latest_file_id(entry.page)?,
            };
            let tx = tx.clone();
            let tx2 = tx.clone();
            let mut last_percent = u32::MAX;
            download::moddb_install_with_progress(
                &game_root,
                &folder,
                file_id,
                entry.overlay.map(|(content, _)| content),
                move |read, total| {
                    // One message per whole percent keeps the channel (and the UI
                    // thread draining it) quiet during multi-GB downloads.
                    if let Some(percent) = (read * 100).checked_div(total) {
                        let percent = percent as u32;
                        if percent != last_percent {
                            last_percent = percent;
                            let _ = tx.send(JobMsg::Progress(read as f32 / total as f32));
                        }
                    }
                },
            )
            .map(|path| {
                let extra = if with_runtimes {
                    crate::tabs::runtimes::ensure_runtimes(&tx2, entry.id)
                } else {
                    String::new()
                };
                format!("Installed {} into {}.{extra}", entry.name, path.display())
            })
        });
    }
}
