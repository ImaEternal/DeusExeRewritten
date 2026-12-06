use crate::*;

/// Game-facing names for the save's Unreal class names.
fn aug_name(class: &str) -> &str {
    match class {
        "AugSpeed" => "Speed Enhancement",
        "AugTarget" => "Targeting",
        "AugCloak" => "Cloak",
        "AugBallistic" => "Ballistic Protection",
        "AugRadarTrans" => "Radar Transparency",
        "AugShield" => "Energy Shield",
        "AugEnviro" => "Environmental Resistance",
        "AugEMP" => "EMP Shield",
        "AugCombat" => "Combat Strength",
        "AugHealing" => "Regeneration",
        "AugStealth" => "Run Silent",
        "AugIFF" => "IFF",
        "AugLight" => "Light",
        "AugMuscle" => "Microfibral Muscle",
        "AugVision" => "Vision Enhancement",
        "AugDrone" => "Spy Drone",
        "AugDefense" => "Aggressive Defense",
        "AugAqualung" => "Aqualung",
        "AugDatalink" => "Infolink",
        "AugHeartLung" => "Synthetic Heart",
        "AugPower" => "Power Recirculator",
        other => other.strip_prefix("Aug").unwrap_or(other),
    }
}

fn skill_name(class: &str) -> &str {
    match class {
        "SkillWeaponHeavy" => "Weapons: Heavy",
        "SkillWeaponPistol" => "Weapons: Pistol",
        "SkillWeaponRifle" => "Weapons: Rifle",
        "SkillWeaponLowTech" => "Weapons: Low-Tech",
        "SkillDemolition" => "Demolition",
        "SkillEnviro" => "Environmental Training",
        "SkillLockpicking" => "Lockpicking",
        "SkillTech" => "Electronics",
        "SkillMedicine" => "Medicine",
        "SkillComputer" => "Computer",
        "SkillSwimming" => "Swimming",
        other => other.strip_prefix("Skill").unwrap_or(other),
    }
}

const RANKS: [&str; 4] = ["UNTRAINED", "TRAINED", "ADVANCED", "MASTER"];

fn difficulty_name(value: f32) -> &'static str {
    match value {
        v if v < 1.0 => "EASY",
        v if v < 1.4 => "MEDIUM",
        v if v < 2.0 => "HARD",
        _ => "REALISTIC",
    }
}

fn saved_at(parts: [i32; 6]) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        parts[0], parts[1], parts[2], parts[3], parts[4]
    )
}

/// Left-aligned fixed-width name so the pips line up in a column.
fn name_cell(ui: &mut Ui, text: &str, color: Color32) {
    ui.allocate_ui_with_layout(
        egui::vec2(168.0, 16.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(168.0);
            ui.add(egui::Label::new(RichText::new(text).color(color).size(11.5)).truncate());
        },
    );
}

/// Row of four pips; filled up to `level`.
fn pips(ui: &mut Ui, level: u8, max: u8, color: Color32) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(max as f32 * 11.0, 10.0), egui::Sense::hover());
    for index in 0..max {
        let cell = egui::Rect::from_min_size(
            rect.min + egui::vec2(index as f32 * 11.0, 1.0),
            egui::vec2(8.0, 8.0),
        );
        if index < level {
            ui.painter().rect_filled(cell, 0.0, color);
        } else {
            ui.painter().rect_stroke(
                cell,
                0.0,
                Stroke::new(1.0f32, LINE),
                egui::StrokeKind::Inside,
            );
        }
    }
}

fn augmentations(ui: &mut Ui, augs: &[dxsave::AugState]) {
    if augs.is_empty() {
        ui.label(RichText::new("No augmentation data in this save.").color(DIM));
        return;
    }
    let installed = augs.iter().filter(|a| a.installed).count();
    ui.label(
        RichText::new(format!("{installed} of {} installed", augs.len()))
            .color(DIM)
            .size(10.5),
    );
    ui.add_space(4.0);
    // Installed first, active ones leading; stable so game order holds within.
    let mut ordered: Vec<_> = augs.iter().collect();
    ordered.sort_by_key(|a| (!a.installed, !a.active));
    for aug in ordered {
        ui.horizontal(|ui| {
            let (tag, color) = match (aug.installed, aug.active) {
                (true, true) => ("ON ", PHOS),
                (true, false) => ("OFF", AMBER),
                _ => ("---", LINE),
            };
            ui.label(RichText::new(tag).font(mono(10.0)).color(color));
            let name = if aug.installed { TEXT } else { DIM };
            name_cell(ui, aug_name(&aug.class), name);
            if aug.installed {
                pips(ui, aug.level, 4, color);
            }
        });
    }
}

fn skills(ui: &mut Ui, skills: &[(String, u8)]) {
    if skills.is_empty() {
        ui.label(RichText::new("No skill data in this save.").color(DIM));
        return;
    }
    for (class, level) in skills {
        ui.horizontal(|ui| {
            name_cell(ui, skill_name(class), TEXT);
            pips(ui, *level, 3, CYAN);
            ui.label(
                RichText::new(RANKS[(*level).min(3) as usize])
                    .font(mono(9.5))
                    .color(if *level == 0 { DIM } else { CYAN }),
            );
        });
    }
}

impl App {
    pub(crate) fn profile_ui(&mut self, ui: &mut Ui) {
        let female = self.profile.as_ref().is_some_and(|p| p.female);
        let texture = if female {
            self.female.texture()
        } else {
            self.male.texture()
        }
        .map(|t| t.id());
        let profile = self.profile.clone();

        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            self.model_column(ui, texture, profile.as_ref());
            ui.vertical(|ui| {
                ui.set_min_width(ui.available_width());
                match &profile {
                    Some(profile) => identity(ui, profile, female),
                    None => self.no_save(ui),
                }
            });
        });

        if let Some(profile) = &profile {
            ui.columns(2, |columns| {
                panel(&mut columns[0], "AUGMENTATIONS", |ui| {
                    augmentations(ui, &profile.details.augs);
                });
                panel(&mut columns[1], "SKILLS", |ui| {
                    skills(ui, &profile.details.skills);
                });
            });
        }
        self.saves_panel(ui);
        self.save_source(ui);
    }

    /// Slot list; clicking a row shows that save in the profile above.
    fn saves_panel(&mut self, ui: &mut Ui) {
        if self.slots.is_empty() {
            return;
        }
        let mut chosen = None;
        let current = self.profile.as_ref().map(|p| p.path.clone());
        panel(ui, "SAVES", |ui| {
            for slot in self.slots.iter().take(12) {
                let selected = current.as_ref().is_some_and(|p| p.starts_with(&slot.dir));
                ui.horizontal(|ui| {
                    let label = format!(
                        "{:<10} {}",
                        slot.name,
                        slot.description
                            .as_deref()
                            .or(slot.location.as_deref())
                            .unwrap_or("")
                    );
                    let when = deusexe_core::crashfmt::timestamp(slot.modified);
                    if ui
                        .selectable_label(selected, RichText::new(label).font(mono(11.5)))
                        .clicked()
                    {
                        chosen = Some(slot.dir.clone());
                    }
                    ui.label(RichText::new(when).font(mono(10.5)).color(DIM));
                });
            }
        });
        if let Some(dir) = chosen {
            self.profile = save::latest(&dir);
            self.save_path_input = dir.display().to_string();
        }
    }

    fn model_column(
        &self,
        ui: &mut Ui,
        texture: Option<egui::TextureId>,
        profile: Option<&save::SaveProfile>,
    ) {
        ui.vertical(|ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(4, 9, 16, 230))
                .stroke(Stroke::new(1.0f32, LINE_HI))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    if let Some(id) = texture {
                        ui.add(egui::Image::new((id, egui::vec2(232.0, 312.0))));
                    }
                });
            let running = crate::frame::active_augs(profile);
            let active: Vec<&str> = running
                .iter()
                .filter(|class| fx::VISIBLE.contains(&class.as_str()))
                .map(|class| aug_name(class))
                .collect();
            let caption = if active.is_empty() {
                "NO VISIBLE AUGS RUNNING".to_owned()
            } else {
                format!("RUNNING: {}", active.join(", ").to_uppercase())
            };
            ui.allocate_ui(egui::vec2(244.0, 30.0), |ui| {
                ui.label(RichText::new(caption).font(mono(9.0)).color(PHOS));
            });
        });
    }

    fn no_save(&self, ui: &mut Ui) {
        ui.label(
            RichText::new("NO SAVE FOUND")
                .font(heading_font(22.0))
                .color(DIM),
        );
        let folder = self.paths.data_dir_or_game_root().join("Save");
        ui.label(
            RichText::new(folder.display().to_string())
                .size(10.5)
                .color(DIM),
        );
        ui.label(
            RichText::new("Showing the default male JC model.")
                .size(11.0)
                .color(DIM),
        );
    }

    fn save_source(&mut self, ui: &mut Ui) {
        let mut open_folder = false;
        let mut refresh = false;
        panel(ui, "SAVE SOURCE", |ui| {
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 330.0).max(200.0);
                path_field(
                    ui,
                    "save_src",
                    &mut self.save_path_input,
                    "a .dxs file or a slot folder",
                    Pick::File(&["dxs"]),
                    width,
                );
                if ui.button("LOAD").clicked() {
                    let path = PathBuf::from(self.save_path_input.trim());
                    self.profile = if path.is_dir() {
                        save::latest(&path)
                    } else if path.is_file() {
                        save::from_file(&path)
                    } else {
                        None
                    };
                    match self.profile {
                        Some(_) => {
                            self.error = None;
                            self.notice = Some("Save loaded.".into());
                        }
                        None => self.error = Some("Could not read that save file/folder.".into()),
                    }
                }
                refresh = ui.button("REFRESH").clicked();
                open_folder = ui.button("OPEN FOLDER").clicked();
            });
        });
        if open_folder {
            let dir = self.save_folder();
            self.open_folder(&dir);
        }
        if refresh {
            self.reload_profile();
        }
    }
}

fn identity(ui: &mut Ui, profile: &save::SaveProfile, female: bool) {
    let details = &profile.details;
    let name = profile
        .character
        .clone()
        .unwrap_or_else(|| "UNKNOWN".to_owned());
    ui.label(
        RichText::new(name.to_uppercase())
            .font(heading_font(26.0))
            .color(TEXT),
    );
    if let Some(description) = &profile.description {
        ui.label(RichText::new(description).color(CYAN).size(12.5));
    }
    ui.add_space(10.0);

    panel(ui, "SUBJECT FILE", |ui| {
        let when = details
            .saved_at
            .map(saved_at)
            .unwrap_or_else(|| deusexe_core::crashfmt::timestamp(profile.modified));
        detail_row(ui, "SAVED", &when);
        if let Some(location) = details.location.as_ref().or(profile.map_name.as_ref()) {
            detail_row(ui, "LOCATION", location);
        }
        if let Some(map) = &profile.map_name {
            detail_row(ui, "MAP", map);
        }
        if let Some(value) = details.difficulty {
            detail_row(ui, "DIFFICULTY", difficulty_name(value));
        }
        if let Some(count) = details.save_count {
            detail_row(ui, "SAVE COUNT", &count.to_string());
        }
        detail_row(
            ui,
            "BODY",
            profile
                .mesh
                .as_deref()
                .unwrap_or(if female { "GFM_Trench" } else { "GM_Trench" }),
        );
        if !details.items.is_empty() {
            detail_row(ui, "CARRYING", &format!("{} item(s)", details.items.len()));
        }
        detail_row(
            ui,
            "SLOT",
            profile
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("save"),
        );
    });

    if !details.vitals.is_empty() {
        panel(ui, "STATUS", |ui| {
            for (key, value) in &details.vitals {
                detail_row(ui, &key.to_uppercase(), &format!("{value:.0}"));
            }
        });
    }
}
