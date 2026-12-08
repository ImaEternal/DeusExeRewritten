use crate::*;

/// Every installed engine under `root`, keyed by id.
pub(crate) fn scan_engines(
    root: &Path,
    system: Option<&Path>,
) -> std::collections::HashMap<String, Option<engine_store::Installed>> {
    engines::ENGINES
        .iter()
        .map(|def| {
            (
                def.id.to_owned(),
                engine_store::installed(root, def.id, system),
            )
        })
        .collect()
}

impl App {
    pub(crate) fn refresh_engines(&mut self) {
        self.renderers = renderer_choices(&self.paths.system_dir, &self.settings.renderer);
        if let Some(install) = &self.install {
            self.borderless_ok = exe_supports_borderless(&install.executable);
            self.gui_scale_ok = exe_supports_gui_scale(&install.executable);
        }
        self.engine_states = scan_engines(&self.engines_root, self.system_dir().as_deref());
        let usable = self.active_engine == engines::ORIGINAL
            || self
                .engine_states
                .get(&self.active_engine)
                .is_some_and(Option::is_some);
        if !usable {
            self.select_engine(engines::ORIGINAL);
        }
    }

    pub(crate) fn select_engine(&mut self, id: &str) {
        self.active_engine = id.to_owned();
        set_launcher_value(&self.config_path, "Engine", id);
    }

    pub(crate) fn install_engine(&mut self, def: &'static EngineDef) {
        let root = self.engines_root.clone();
        let system = if def.in_system {
            match self.system_dir() {
                Some(dir) => Some(dir),
                None => {
                    self.error = Some("Set your Deus Ex folder first; this engine installs into its System folder.".into());
                    return;
                }
            }
        } else {
            None
        };
        let with_runtimes = self.install_runtimes && crate::tabs::runtimes::offer_for(def.id);
        self.start_job(format!("Installing {}…", def.name), move |tx| {
            let tx = tx.clone();
            let tx2 = tx.clone();
            let mut last = u32::MAX;
            let done = engine_store::install_latest(
                &root,
                def.id,
                def.repo,
                def.prerelease,
                &def.asset_ok,
                def.exe,
                system.as_deref(),
                move |read, total| {
                    if let Some(percent) = (read * 100).checked_div(total)
                        && percent as u32 != last
                    {
                        last = percent as u32;
                        let _ = tx.send(JobMsg::Progress(read as f32 / total as f32));
                    }
                },
            )?;
            let extra = if with_runtimes {
                crate::tabs::runtimes::ensure_runtimes(&tx2, def.id)
            } else {
                String::new()
            };
            Ok(format!("{} {} is installed.{extra}", def.name, done.tag))
        });
    }

    pub(crate) fn system_dir(&self) -> Option<PathBuf> {
        self.install.as_ref().map(|i| i.system_dir.clone())
    }

    fn uninstall_engine(&mut self, def: &'static EngineDef) {
        match engine_store::uninstall(&self.engines_root, def.id, self.system_dir().as_deref()) {
            Ok(()) => {
                self.notice = Some(format!(
                    "{} removed. The game's own files are back as they were.",
                    def.name
                ));
                self.refresh_engines();
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub(crate) fn engines_ui(&mut self, ui: &mut Ui) {
        let busy = self.job.is_some();
        let mut choose: Option<&'static str> = None;
        let mut install: Option<&'static EngineDef> = None;
        let mut remove: Option<&'static EngineDef> = None;
        let mut open_dir: Option<PathBuf> = None;
        let mut test: Option<PathBuf> = None;

        panel(ui, "GAME ENGINE", |ui| {
            ui.label(
                RichText::new("Pick what runs Deus Ex. Engines install into the launcher's own folder and can be removed cleanly; the game files are never changed.")
                    .color(DIM)
                    .size(12.0),
            );
            ui.add_space(8.0);
            engine_card(
                ui,
                "Original",
                "The stock DeusEx.exe, or Deus Exe if you installed it. The only engine mods and patches are guaranteed for.",
                None,
                self.active_engine == engines::ORIGINAL,
                |ui, active| {
                    if ui.add_enabled(!active, egui::Button::new("USE")).clicked() {
                        choose = Some(engines::ORIGINAL);
                    }
                },
            );
            for def in engines::ENGINES {
                let state = self.engine_states.get(def.id).and_then(|s| s.as_ref());
                let mut detail = format!("{}  ·  {}  ·  {}", def.repo, def.license, def.status);
                if let Some(state) = state {
                    let issues = engines::diagnose(&state.exe, state.files.as_deref());
                    if !issues.is_empty() {
                        detail.push_str(&format!("\nPROBLEM: {}", issues.join("; ")));
                    }
                }
                let active = self.active_engine == def.id;
                let confirm_key = format!("remove_{}", def.id);
                let armed = self.confirm.as_deref() == Some(confirm_key.as_str());
                let mut arm = false;
                engine_card(
                    ui,
                    def.name,
                    def.blurb,
                    Some((&detail, state.map(|s| s.tag.as_str()))),
                    active,
                    |ui, active| {
                        if let Some(state) = state {
                            if ui.button("OPEN FOLDER").clicked() {
                                open_dir = Some(state.dir.clone());
                            }
                            if def.id == "dxengine"
                                && ui.add_enabled(!busy, egui::Button::new("TEST")).clicked()
                            {
                                test = Some(state.exe.clone());
                            }
                            if ui.add_enabled(!active, egui::Button::new("USE")).clicked() {
                                choose = Some(def.id);
                            }
                            if ui.add_enabled(!busy, egui::Button::new("UPDATE")).clicked() {
                                install = Some(def);
                            }
                            let label = if armed { "CONFIRM REMOVE" } else { "UNINSTALL" };
                            if ui.add_enabled(!busy, egui::Button::new(label)).clicked() {
                                if armed {
                                    remove = Some(def)
                                } else {
                                    arm = true
                                }
                            }
                        } else if ui
                            .add_enabled(!busy, egui::Button::new("INSTALL LATEST"))
                            .clicked()
                        {
                            install = Some(def);
                        }
                    },
                );
                if arm {
                    self.confirm = Some(confirm_key);
                }
            }
        });

        if let Some(exe) = test {
            self.start_job("Testing the engine…", move |_| {
                let dir = exe.parent().unwrap_or(Path::new(".")).to_path_buf();
                #[cfg(windows)]
                {
                    return match deusexe_win::shell_test_engine(&exe, &dir) {
                        Ok(None) => Ok("The engine starts cleanly.".into()),
                        Ok(Some(code)) => {
                            let hint = recovery::windows_hint(code)
                                .unwrap_or("see the engine's log in %LOCALAPPDATA%\\DXEngine");
                            Err(format!("The engine exited with code 0x{code:08X}: {hint}"))
                        }
                        Err(e) => Err(format!("Windows would not start it: {e}")),
                    };
                }
                #[cfg(not(windows))]
                {
                    let out = std::process::Command::new(&exe)
                        .arg("--version")
                        .current_dir(&dir)
                        .output()
                        .map_err(|e| format!("Could not start it: {e}"))?;
                    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    match out.status.code() {
                        Some(0) => Ok(format!("The engine starts: {text}")),
                        Some(code) => Err(format!("The engine exited with code {code}")),
                        None => Err("The engine was stopped by a signal.".into()),
                    }
                }
            });
        }
        if let Some(dir) = open_dir {
            self.open_folder(&dir);
        }
        if let Some(id) = choose {
            self.select_engine(id);
        }
        if let Some(def) = install {
            if def.id == "dxrust" {
                self.pending = Some(Pending::Engine(def));
            } else {
                self.install_engine(def);
            }
        }
        if let Some(def) = remove {
            self.confirm = None;
            if self.active_engine == def.id {
                self.select_engine(engines::ORIGINAL);
            }
            self.uninstall_engine(def);
        }
    }
}

fn engine_card(
    ui: &mut Ui,
    name: &str,
    blurb: &str,
    detail: Option<(&str, Option<&str>)>,
    active: bool,
    buttons: impl FnOnce(&mut Ui, bool),
) {
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(PANEL_2)
        .stroke(Stroke::new(1.0f32, if active { PHOS } else { LINE }))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).color(TEXT).size(15.0).strong());
                if active {
                    ui.label(RichText::new("IN USE").font(mono(10.0)).color(PHOS));
                }
                if let Some((text, _)) = detail
                    && let Some(repo) = text.split("  ·  ").next()
                {
                    ui.hyperlink_to(
                        RichText::new("GITHUB").font(mono(10.0)),
                        format!("https://github.com/{repo}"),
                    );
                }
                if let Some((_, Some(tag))) = detail {
                    ui.label(
                        RichText::new(format!("installed {tag}"))
                            .font(mono(10.0))
                            .color(CYAN),
                    );
                }
            });
            ui.label(RichText::new(blurb).color(DIM).size(12.0));
            if let Some((text, _)) = detail {
                ui.label(RichText::new(text).font(mono(10.0)).color(DIM));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| buttons(ui, active));
        });
}
