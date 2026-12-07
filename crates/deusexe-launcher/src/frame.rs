//! Per-frame loop: animation, layout and repaint scheduling.

use crate::*;

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        tray::reap(&mut self.tray);
        self.update_ui(ctx);
        // Nothing animates while the window is hidden or in the background, so
        // the launcher idles at zero CPU until egui gets an event again.
        let animate = ctx.input(|i| {
            let viewport = i.viewport();
            viewport.focused.unwrap_or(true) && !viewport.minimized.unwrap_or(false)
        });
        if animate {
            let dt = ctx.input(|i| i.stable_dt).min(0.05);
            self.logo_time += dt;
            let angle = self.logo_time * 0.9;
            let mut image = self.logo.render_chrome(angle, LOGO_SIZE.0, LOGO_SIZE.1);
            if let Some(ball) = self.logo.logo_ball(angle, LOGO_SIZE.0, LOGO_SIZE.1) {
                fx::electricity(&mut image, self.logo_time, ball);
            }
            self.logo_texture.set(image, TextureOptions::LINEAR);
            self.player_time += dt;
        }
        if self.tab == Tab::Profile {
            let female = self.profile.as_ref().is_some_and(|p| p.female);
            // JC's default skins live in the game class defaults, so any save
            // identifies a textured pawn; only no save at all is a wireframe.
            let skinned = self.profile.is_some();
            let angle = std::f32::consts::PI + (self.player_time * 0.5).sin() * 0.45;
            let active = active_augs(self.profile.as_ref());
            let active: Vec<&str> = active.iter().map(String::as_str).collect();
            let avatar = if female {
                &mut self.female
            } else {
                &mut self.male
            };
            // The slow turn reads the same at half rate, and the pass is the dearest per-frame cost.
            let due = ((self.player_time * 25.0) as u32).is_multiple_of(2);
            if (animate && due) || avatar.texture().is_none() {
                avatar.render(ctx, angle, skinned, PLAYER_SIZE, &active, self.player_time);
            }
        }
        self.poll_job(ctx);

        if animate && self.rain_on {
            self.rain.step(ctx.input(|i| i.stable_dt).min(0.05));
        }
        paint_background(ctx);
        if self.rain_on {
            self.rain.paint(ctx);
        }

        egui::SidePanel::left("nav")
            .exact_width(200.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(4, 9, 16, 238))
                    .stroke(Stroke::new(1.0f32, LINE))
                    .inner_margin(egui::Margin::symmetric(12, 16)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(icon) = &self.icon {
                        ui.add(egui::Image::new((icon.id(), egui::vec2(34.0, 34.0))));
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("DEUS EXE")
                                .font(heading_font(15.0))
                                .color(TEXT),
                        );
                        ui.label(
                            RichText::new("REWRITTEN // LAUNCHER")
                                .font(mono(8.5))
                                .color(PHOS),
                        );
                    });
                });
                ui.add_space(22.0);
                let items = [
                    (Tab::Settings, "CONFIG", Icon::Sliders),
                    (Tab::Profile, "PROFILE", Icon::User),
                    (Tab::Mods, "MODS", Icon::Mods),
                    (Tab::DataDirs, "DATA", Icon::Folder),
                    (Tab::Downloads, "DOWNLOAD", Icon::Download),
                    (Tab::Multiplayer, "MULTIPLAYER", Icon::Shield),
                    (Tab::Engines, "ENGINES", Icon::Gear),
                    (Tab::Runtimes, "RUNTIMES", Icon::Download),
                    (Tab::Editor, "EDITOR", Icon::Mods),
                    (Tab::Shots, "SHOTS", Icon::Monitor),
                ];
                for (index, (tab, label, icon)) in items.into_iter().enumerate() {
                    nav_item(ui, &mut self.tab, tab, index + 1, label, icon);
                }
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    if self.install.is_some() {
                        if primary_button(ui, "LAUNCH GAME", self.job.is_none()).clicked() {
                            self.begin_launch(ctx, false);
                        }
                        ui.add_space(6.0);
                        let safe = egui::Button::new(RichText::new("SAFE MODE").font(mono(11.0)));
                        if ui.add_sized([ui.available_width(), 26.0], safe).clicked() {
                            self.begin_launch(ctx, true);
                        }
                    }
                    ui.add_space(14.0);
                    let root = self.game_root.display().to_string();
                    lamp(ui, self.install.is_some(), &shorten_path(&root, 24));
                    let issues = &self.install_issues;
                    let label = if issues.is_empty() {
                        "FILES COMPLETE".to_owned()
                    } else {
                        format!("MISSING {} FILES", issues.len())
                    };
                    lamp(ui, issues.is_empty(), &label).on_hover_text(issues.join("\n"));
                    lamp(ui, true, &self.render_summary())
                        .on_hover_text("The renderer the game uses; with dgVoodoo installed, the API it draws through.");
                    lamp(
                        ui,
                        !self.recovery,
                        if self.recovery {
                            "UNCLEAN EXIT"
                        } else {
                            "CLEAN EXIT"
                        },
                    );
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 16)))
            .show(ctx, |ui| {
                if self.install.is_none() {
                    self.locate_ui(ui);
                    ui.add_space(8.0);
                }
                self.header(ui);
                ui.add_space(8.0);
                self.status_ui(ui);
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Settings => self.settings_ui(ui),
                    Tab::Profile => self.profile_ui(ui),
                    Tab::Mods => self.mods_ui(ui),
                    Tab::DataDirs => self.data_dirs_ui(ui),
                    Tab::Downloads => {
                        self.downloads_ui(ui);
                        self.patches_ui(ui);
                    }
                    Tab::Multiplayer => self.multiplayer_ui(ui),
                    Tab::Engines => self.engines_ui(ui),
                    Tab::Runtimes => self.runtimes_ui(ui),
                    Tab::Editor => self.editor_ui(ui),
                    Tab::Shots => self.shots_ui(ui),
                });
            });
        if devtools::demo_launch(ctx) {
            self.begin_launch(ctx, false);
        }
        self.pending_dialog(ctx);
        self.launch_overlay(ctx);
        self.intro_overlay(ctx);
        paint_scanlines(ctx);
        devtools::capture_if_asked(ctx);

        if animate {
            ctx.request_repaint_after(FRAME_TIME);
        }
    }
}

/// Classes of the augmentations running in the save. `DEUSEXE_DEMO_AUGS`
/// (comma separated classes) stands in for a save, to preview effects.
pub(crate) fn active_augs(profile: Option<&save::SaveProfile>) -> Vec<String> {
    if let Some(demo) = devtools::demo_augs() {
        return demo;
    }
    profile
        .map(|p| {
            p.details
                .augs
                .iter()
                .filter(|a| a.installed && a.active)
                .map(|a| a.class.clone())
                .collect()
        })
        .unwrap_or_default()
}
