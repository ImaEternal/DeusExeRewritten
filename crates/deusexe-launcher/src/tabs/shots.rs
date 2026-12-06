use crate::*;

impl App {
    pub(crate) fn shots_ui(&mut self, ui: &mut Ui) {
        if !self.shots.scanned {
            self.rescan_shots();
        }
        self.load_thumbs(ui.ctx(), 2);
        let mut rescan = false;
        let mut open_folder = false;
        let mut delete: Option<PathBuf> = None;

        if let Some(path) = self.shots.open.clone() {
            self.shot_viewer(ui, &path, &mut delete);
        } else {
            panel(ui, "SCREENSHOTS", |ui| {
                ui.horizontal(|ui| {
                    rescan = ui.button("REFRESH").clicked();
                    open_folder = ui.button("OPEN FOLDER").clicked();
                    ui.label(
                        RichText::new(format!("{} found", self.shots.files.len()))
                            .color(DIM)
                            .size(11.0),
                    );
                });
                if self.shots.files.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Nothing yet. Take one in game with the screenshot key; ShotNNNN files appear here.")
                            .color(DIM),
                    );
                }
                let mut open = None;
                ui.horizontal_wrapped(|ui| {
                    for path in self.shots.files.iter().take(48) {
                        let texture = self.shots.thumbs.get(path).and_then(|t| t.as_ref());
                        let size = egui::vec2(224.0, 140.0);
                        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                        ui.painter().rect_filled(rect, 0.0, PANEL_2);
                        if let Some(texture) = texture {
                            let fit = fit_inside(texture.size_vec2(), size);
                            ui.painter().image(
                                texture.id(),
                                egui::Rect::from_center_size(rect.center(), fit),
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                Color32::WHITE,
                            );
                        }
                        let edge = if response.hovered() { PHOS } else { LINE };
                        ui.painter().rect_stroke(
                            rect,
                            0.0,
                            Stroke::new(1.0f32, edge),
                            egui::StrokeKind::Inside,
                        );
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        response.clone().on_hover_text(name);
                        if response.clicked() {
                            open = Some(path.clone());
                        }
                    }
                });
                if let Some(path) = open {
                    self.shots.full = shots::load(&path, 1600).map(|image| {
                        ui.ctx()
                            .load_texture("shot_full", image, TextureOptions::LINEAR)
                    });
                    self.shots.open = Some(path);
                }
            });
        }

        if open_folder {
            let dir = self
                .shots
                .files
                .first()
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| self.paths.system_dir.clone());
            self.open_folder(&dir);
        }
        if rescan {
            self.rescan_shots();
        }
        if let Some(path) = delete {
            match std::fs::remove_file(&path) {
                Ok(()) => {
                    self.notice = Some("Screenshot deleted.".into());
                    self.shots.open = None;
                    self.shots.full = None;
                    self.rescan_shots();
                }
                Err(error) => self.error = Some(format!("Could not delete it: {error}")),
            }
        }
    }

    fn shot_viewer(&mut self, ui: &mut Ui, path: &Path, delete: &mut Option<PathBuf>) {
        let index = self.shots.files.iter().position(|p| p == path).unwrap_or(0);
        let mut step: i32 = 0;
        panel(ui, "SCREENSHOT", |ui| {
            ui.horizontal(|ui| {
                if ui.button("BACK").clicked() {
                    self.shots.open = None;
                    self.shots.full = None;
                }
                if ui
                    .add_enabled(index > 0, egui::Button::new("PREVIOUS"))
                    .clicked()
                {
                    step = -1;
                }
                if ui
                    .add_enabled(
                        index + 1 < self.shots.files.len(),
                        egui::Button::new("NEXT"),
                    )
                    .clicked()
                {
                    step = 1;
                }
                let key = format!("shot_delete_{}", path.display());
                let armed = self.confirm.as_deref() == Some(key.as_str());
                if ui
                    .button(if armed { "CONFIRM DELETE" } else { "DELETE" })
                    .clicked()
                {
                    if armed {
                        *delete = Some(path.to_path_buf());
                        self.confirm = None;
                    } else {
                        self.confirm = Some(key);
                    }
                }
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ui.label(RichText::new(name).font(mono(11.0)).color(DIM));
            });
            if let Some(texture) = &self.shots.full {
                let room = egui::vec2(ui.available_width(), 480.0);
                let fit = fit_inside(texture.size_vec2(), room);
                ui.add(egui::Image::new((texture.id(), fit)));
            } else {
                ui.label(RichText::new("This file could not be read as an image.").color(RED));
            }
        });
        if step != 0 {
            let next = (index as i32 + step).clamp(0, self.shots.files.len() as i32 - 1) as usize;
            if let Some(next) = self.shots.files.get(next).cloned() {
                self.shots.full = shots::load(&next, 1600).map(|image| {
                    ui.ctx()
                        .load_texture("shot_full", image, TextureOptions::LINEAR)
                });
                self.shots.open = Some(next);
            }
        }
    }
}

/// `size` scaled down (never up) to fit inside `room`, keeping its shape.
fn fit_inside(size: egui::Vec2, room: egui::Vec2) -> egui::Vec2 {
    if size.x <= 0.0 || size.y <= 0.0 {
        return room;
    }
    size * (room.x / size.x).min(room.y / size.y).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_keeps_shape_and_never_enlarges() {
        let big = fit_inside(egui::vec2(1600.0, 800.0), egui::vec2(800.0, 800.0));
        assert_eq!(big, egui::vec2(800.0, 400.0));
        assert_eq!(
            fit_inside(egui::vec2(10.0, 10.0), egui::vec2(800.0, 800.0)),
            egui::vec2(10.0, 10.0)
        );
    }
}
