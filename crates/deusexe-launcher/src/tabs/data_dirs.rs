use crate::*;

impl App {
    pub(crate) fn data_dirs_ui(&mut self, ui: &mut Ui) {
        panel(ui, "CUSTOM PATHS", |ui| {
            ui.label(
                RichText::new(
                    "Checked folders are written to [Core.System] Paths; .int folders go to [DeusExe] IntPaths.",
                )
                .color(DIM)
                .size(12.0),
            );
            ui.add_space(8.0);
            if self.data_dirs.is_empty() {
                ui.label(
                    RichText::new("No package folders found.")
                        .color(DIM)
                        .italics(),
                );
            }
            for row in &mut self.data_dirs {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut row.checked, "");
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&row.dir).strong().size(13.0));
                        ui.label(
                            RichText::new(row.entries.join("  /  "))
                                .color(DIM)
                                .size(10.0),
                        );
                    });
                });
                ui.separator();
            }
            if ui.button("SAVE DATA DIRECTORIES").clicked() {
                let mut system = read_ini(&self.paths.system_ini).unwrap_or_default();
                let checked: Vec<String> = self
                    .data_dirs
                    .iter()
                    .filter(|row| row.checked)
                    .flat_map(|row| row.entries.iter().cloned())
                    .collect();
                datadirs::apply(&mut system, &self.default_paths, &checked);
                match write_ini(&self.paths.system_ini, &system) {
                    Ok(()) => {
                        self.notice = Some("Data directories saved.".into());
                        self.error = None;
                        self.refresh_data_dirs();
                    }
                    Err(error) => {
                        self.error = Some(format!("Could not save data directories: {error}"))
                    }
                }
            }
        });

        panel(ui, "ALWAYS LOADED", |ui| {
            ui.label(
                RichText::new("From Default.ini; re-added automatically.")
                    .color(DIM)
                    .size(12.0),
            );
            for path in &self.default_paths {
                ui.label(RichText::new(path).monospace().color(DIM).size(11.0));
            }
        });
    }
}
