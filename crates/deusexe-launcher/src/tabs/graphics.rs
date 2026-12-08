use crate::*;
use deusexe_modkit::wrapper;

impl App {
    /// What draws the game: the chosen renderer, and dgVoodoo's output API
    /// when it is installed and wraps that renderer.
    pub(crate) fn render_summary(&self) -> String {
        let class = &self.settings.renderer;
        let api = deusexe_core::renderers::api_label(class);
        let api = if api.is_empty() { class.as_str() } else { api };
        let wrapped = matches!(api, "DX7" | "DX9")
            && self
                .system_dir()
                .is_some_and(|s| wrapper::conf_path(&s).is_file());
        if !wrapped {
            return format!("RENDER {api}");
        }
        let out = match self.dgv_output.as_str() {
            o if o.starts_with("d3d12") => "DX12",
            "d3d11warp" => "DX11 WARP",
            _ => "DX11",
        };
        format!("RENDER {api} > {out}")
    }

    fn wrapper_dir(&self) -> PathBuf {
        self.engines_root.with_file_name("tools").join("dgvoodoo")
    }

    pub(crate) fn install_wrapper(&mut self) {
        let Some(system) = self.system_dir() else {
            self.error = Some("Set your Deus Ex folder first.".into());
            return;
        };
        let (dir, output, scaling) = (
            self.wrapper_dir(),
            self.dgv_output.clone(),
            self.dgv_scaling.clone(),
        );
        self.start_job("Installing dgVoodoo2…", move |tx| {
            let tx = tx.clone();
            let mut last = u32::MAX;
            let tag =
                wrapper::install_latest(&dir, &system, &output, &scaling, move |read, total| {
                    if let Some(percent) = (read * 100).checked_div(total)
                        && percent as u32 != last
                    {
                        last = percent as u32;
                        let _ = tx.send(JobMsg::Progress(read as f32 / total as f32));
                    }
                })?;
            Ok(format!(
                "dgVoodoo2 {tag} is installed. Use a Direct3D renderer, then launch."
            ))
        });
    }

    pub(crate) fn graphics_ui(&mut self, ui: &mut Ui) {
        let busy = self.job.is_some();
        let system = self.system_dir();
        let tag = system
            .as_deref()
            .and_then(|s| wrapper::installed_tag(&self.wrapper_dir(), s));
        let (mut install, mut apply, mut remove) = (false, false, false);
        panel(ui, "GRAPHICS API", |ui| {
            let api = deusexe_core::renderers::api_label(&self.settings.renderer);
            ui.label(
                RichText::new(format!(
                    "Current renderer: {}{}",
                    self.settings.renderer,
                    if api.is_empty() {
                        String::new()
                    } else {
                        format!("  ({api})")
                    }
                ))
                .font(mono(11.0))
                .color(DIM),
            );
            ui.label(
                RichText::new("Native renderers for DX9, DX10 and OpenGL are in the Patches list, and the Unreal Engine 1 renderers there are the best default. dgVoodoo2 is only worth it for the stock DX7 renderer, or to get its scaling options: it draws the game's DirectX 7 and 9 renderers through DX11 or DX12, and it cannot wrap the DX10 renderer. With a native DX9 or DX10 renderer it mostly adds a conversion layer and its watermark.")
                    .color(DIM)
                    .size(12.0),
            );
            ui.horizontal(|ui| {
                ui.hyperlink_to(
                    RichText::new("GITHUB").font(mono(10.0)),
                    format!("https://github.com/{}", wrapper::REPO),
                );
                if let Some(tag) = &tag {
                    ui.label(
                        RichText::new(format!("installed {tag}"))
                            .font(mono(10.0))
                            .color(CYAN),
                    );
                }
            });
            ui.add_space(4.0);
            row(ui, "Output API", |ui| {
                let label = wrapper::OUTPUTS
                    .iter()
                    .find(|(k, _)| *k == self.dgv_output)
                    .map_or("Best available", |(_, l)| *l);
                egui::ComboBox::from_id_salt("dgv_output")
                    .width(260.0)
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for (key, text) in wrapper::OUTPUTS {
                            ui.selectable_value(&mut self.dgv_output, key.to_owned(), text);
                        }
                    });
            });
            row(ui, "Screen scaling", |ui| {
                let label = wrapper::SCALINGS
                    .iter()
                    .find(|(k, _)| *k == self.dgv_scaling)
                    .map_or("Default", |(_, l)| *l);
                egui::ComboBox::from_id_salt("dgv_scaling")
                    .width(260.0)
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for (key, text) in wrapper::SCALINGS {
                            ui.selectable_value(&mut self.dgv_scaling, key.to_owned(), text);
                        }
                    });
            });
            ui.horizontal(|ui| {
                let enabled = !busy && system.is_some();
                let label = if tag.is_some() { "UPDATE" } else { "INSTALL" };
                install = ui.add_enabled(enabled, egui::Button::new(label)).clicked();
                apply = ui
                    .add_enabled(enabled && tag.is_some(), egui::Button::new("APPLY OPTIONS"))
                    .clicked();
                remove = ui
                    .add_enabled(enabled && tag.is_some(), egui::Button::new("REMOVE"))
                    .clicked();
            });
        });
        if launcher_value(&self.config_path, "DgvOutput").as_deref() != Some(&self.dgv_output) {
            set_launcher_value(&self.config_path, "DgvOutput", &self.dgv_output);
        }
        if launcher_value(&self.config_path, "DgvScaling").as_deref() != Some(&self.dgv_scaling) {
            set_launcher_value(&self.config_path, "DgvScaling", &self.dgv_scaling);
        }
        if install {
            self.install_wrapper();
        }
        if apply && let Some(system) = &system {
            match wrapper::apply(system, &self.dgv_output, &self.dgv_scaling) {
                Ok(()) => self.notice = Some("dgVoodoo2 options applied.".into()),
                Err(e) => self.error = Some(e),
            }
        }
        if remove && let Some(system) = &system {
            match wrapper::uninstall(&self.wrapper_dir(), system) {
                Ok(()) => {
                    self.notice =
                        Some("dgVoodoo2 removed; the game's files are back as they were.".into())
                }
                Err(e) => self.error = Some(e),
            }
        }
    }
}
