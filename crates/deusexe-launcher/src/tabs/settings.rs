use crate::*;

impl App {
    pub(crate) fn settings_ui(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.columns(2, |cols| {
            self.display_panel(&mut cols[0]);
            self.fixes_panel(&mut cols[1]);
            self.audio_panel(&mut cols[1]);
        });
        self.graphics_ui(ui);
        self.folders_panel(ui);
        ui.add_space(8.0);
        if amber_button(ui, "SAVE SETTINGS").clicked() {
            self.save_settings();
        }
        ui.add_space(8.0);
    }

    fn folders_panel(&mut self, ui: &mut Ui) {
        panel(ui, "FOLDERS", |ui| {
            let width = ui.available_width() - 130.0;
            row(ui, "Save folder", |ui| {
                path_field(
                    ui,
                    "save_dir",
                    &mut self.save_dir_setting,
                    "default: Documents\\Deus Ex\\Save",
                    Pick::Folder,
                    width,
                );
            });
            row(ui, "Config file", |ui| {
                path_field(
                    ui,
                    "config_file",
                    &mut self.config_file_setting,
                    "default: game System\\DeusEx.ini",
                    Pick::File(&["ini"]),
                    width,
                );
            });
            ui.horizontal(|ui| {
                if ui.button("APPLY FOLDERS").clicked() {
                    match save_launcher_settings(
                        &self.config_path,
                        &self.game_root,
                        &self.save_dir_setting,
                        &self.config_file_setting,
                    ) {
                        Ok(()) => {
                            self.notice = Some("Folder preferences saved.".into());
                            self.error = None;
                        }
                        Err(error) => self.error = Some(format!("Could not save folders: {error}")),
                    }
                }
                if ui.button("OPEN SAVE FOLDER").clicked() {
                    let dir = self.save_folder();
                    self.open_folder(&dir);
                }
                if ui.button("OPEN CONFIG FILE").clicked() {
                    let file = if !self.config_file_setting.is_empty() {
                        PathBuf::from(&self.config_file_setting)
                    } else {
                        self.paths.system_ini.clone()
                    };
                    if let Err(error) = open_file(&file) {
                        self.error = Some(error);
                    }
                }
            });
        });
    }

    fn display_panel(&mut self, ui: &mut Ui) {
        panel(ui, "DISPLAY", |ui| {
            row(ui, "Window mode", |ui| {
                ui.radio_value(&mut self.mode, Mode::Borderless, "Borderless");
                ui.radio_value(&mut self.mode, Mode::Fullscreen, "Fullscreen");
                ui.radio_value(&mut self.mode, Mode::Windowed, "Windowed");
            });
            row(ui, "", |ui| {
                ui.checkbox(
                    &mut self.settings.borderless_all_monitors,
                    "Span borderless across all monitors",
                );
            });
            if self.mode == Mode::Borderless && !self.borderless_ok {
                row(ui, "", |ui| {
                    ui.label(
                        RichText::new("This DeusEx.exe has no borderless mode: fullscreen at the same size is used instead.")
                            .color(AMBER)
                            .size(11.0),
                    );
                });
            }
            row(ui, "Resolution", |ui| {
                let current = format!("{}x{}", self.settings.res_x, self.settings.res_y);
                egui::ComboBox::from_id_salt("resolution")
                    .width(200.0)
                    .selected_text(if self.custom_resolution {
                        "Custom".to_owned()
                    } else {
                        current.clone()
                    })
                    .show_ui(ui, |ui| {
                        for (w, h) in &self.resolutions {
                            let label = format!("{w} x {h}");
                            if ui
                                .selectable_label(
                                    !self.custom_resolution && current == format!("{w}x{h}"),
                                    label,
                                )
                                .clicked()
                            {
                                self.settings.res_x = *w;
                                self.settings.res_y = *h;
                                self.custom_resolution = false;
                            }
                        }
                        if ui
                            .selectable_label(self.custom_resolution, "Custom")
                            .clicked()
                        {
                            self.custom_resolution = true;
                        }
                    });
                if self.custom_resolution {
                    ui.add(egui::DragValue::new(&mut self.settings.res_x).range(1..=16384));
                    ui.label(RichText::new("x").color(DIM));
                    ui.add(egui::DragValue::new(&mut self.settings.res_y).range(1..=16384));
                }
            });
            if let Some(desktop) = self.desktop {
                row(ui, "", |ui| {
                    ui.label(
                        RichText::new(format!("Screen {}x{}", desktop.0, desktop.1))
                            .font(mono(10.0))
                            .color(DIM),
                    );
                    if ui.button("FIT SCREEN").clicked() {
                        self.settings.res_x = desktop.0;
                        self.settings.res_y = desktop.1;
                        self.custom_resolution = false;
                    }
                });
                if let Some(warning) = display_fix::resolution_warning(
                    self.mode == Mode::Fullscreen
                        || (self.mode == Mode::Borderless && !self.borderless_ok),
                    self.mode == Mode::Borderless && self.borderless_ok,
                    self.mode == Mode::Windowed,
                    (self.settings.res_x, self.settings.res_y),
                    desktop,
                    &self.resolutions,
                ) {
                    row(ui, "", |ui| {
                        ui.label(RichText::new(warning).color(AMBER).size(11.0));
                    });
                }
            }
            row(ui, "Colour depth", |ui| {
                ui.radio_value(&mut self.settings.bit_depth, 16, "16-bit");
                ui.radio_value(&mut self.settings.bit_depth, 32, "32-bit");
            });
            row(ui, "Field of view", |ui| {
                ui.checkbox(&mut self.settings.auto_fov, "Auto");
                ui.add(
                    egui::DragValue::new(&mut self.settings.fov)
                        .range(60.0..=150.0)
                        .speed(0.2),
                );
            });
            row(ui, "GUI scale", |ui| {
                egui::ComboBox::from_id_salt("gui_scale")
                    .width(200.0)
                    .selected_text(if self.settings.gui_scale == 0 {
                        "Off".to_owned()
                    } else {
                        format!("x{}", self.settings.gui_scale)
                    })
                    .show_ui(ui, |ui| {
                        for scale in 0..=MAX_GUI_SCALE {
                            let label = if scale == 0 {
                                "Off".to_owned()
                            } else {
                                format!("x{scale}")
                            };
                            ui.selectable_value(&mut self.settings.gui_scale, scale, label);
                        }
                    });
            });
            if self.active_engine == engines::ORIGINAL
                && !self.gui_scale_ok
                && self.settings.gui_scale > 1
            {
                row(ui, "", |ui| {
                    ui.label(
                        RichText::new("Stock DeusEx.exe ignores GUIScalingFix (requires Kentie's DeusExe, OpenDE, or DX RUST).")
                            .color(AMBER)
                            .size(11.0),
                    );
                });
            }
            row(ui, "Renderer", |ui| {
                egui::ComboBox::from_id_salt("renderer")
                    .width(250.0)
                    .selected_text(renderer_label(&self.renderers, &self.settings.renderer))
                    .show_ui(ui, |ui| {
                        for renderer in &self.renderers {
                            let api = deusexe_core::renderers::api_label(&renderer.class);
                            let text = if api.is_empty() {
                                renderer.caption.clone()
                            } else {
                                format!("{}  ({api})", renderer.caption)
                            };
                            ui.selectable_value(
                                &mut self.settings.renderer,
                                renderer.class.clone(),
                                text,
                            );
                        }
                    });
            });
            row(ui, "", |ui| {
                ui.checkbox(&mut self.settings.detail_textures, "Detail textures");
            });
        });
    }

    fn fixes_panel(&mut self, ui: &mut Ui) {
        panel(ui, "FIXES", |ui| {
            ui.checkbox(
                &mut self.settings.raw_input,
                "Raw mouse input (no acceleration)",
            );
            ui.checkbox(
                &mut self.settings.subtitle_fix,
                "Subtitle fix for wide screens",
            );
            if ui
                .checkbox(
                    &mut self.dpi_fix,
                    "Stop Windows scaling the game on high-DPI screens",
                )
                .changed()
            {
                set_launcher_value(
                    &self.config_path,
                    "DpiFix",
                    if self.dpi_fix { "1" } else { "0" },
                );
            }
            ui.checkbox(&mut self.settings.single_cpu, "Run on a single CPU core");
            ui.checkbox(&mut self.settings.verbose_logging, "Verbose logging");
        });
    }

    fn audio_panel(&mut self, ui: &mut Ui) {
        panel(ui, "AUDIO AND TIMING", |ui| {
            ui.checkbox(&mut self.settings.direct_sound, "DirectSound");
            row(ui, "Audio latency", |ui| {
                ui.add(
                    egui::DragValue::new(&mut self.settings.audio_latency)
                        .range(0..=1000)
                        .suffix(" ms"),
                );
            });
            row(ui, "FPS limit", |ui| {
                ui.add(
                    egui::DragValue::new(&mut self.settings.fps_limit)
                        .range(0..=1000)
                        .suffix(" fps"),
                );
                ui.label(RichText::new("0 = unlimited").color(DIM).size(11.0));
            });
        });
    }
}

fn renderer_label(renderers: &[Renderer], class: &str) -> String {
    let caption = renderers
        .iter()
        .find(|r| r.class == class)
        .map_or(class, |r| r.caption.as_str());
    let api = deusexe_core::renderers::api_label(class);
    if api.is_empty() {
        caption.to_owned()
    } else {
        format!("{caption}  ({api})")
    }
}
