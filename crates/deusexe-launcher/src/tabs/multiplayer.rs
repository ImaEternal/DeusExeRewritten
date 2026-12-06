use crate::*;
use patches::PATCHES;
use tabs::patches::run_patch_install;

/// Patches the setup installs, in order: renderer, then the mod.
const STEPS: [&str; 2] = ["cwdohnal-d3d9", "dxmtl"];

/// What is already on disk, found before anything is installed.
#[derive(Clone, Default)]
pub(crate) struct MpScan {
    /// Per `STEPS`: the files are in System, whoever put them there.
    present: [bool; 2],
    master_ok: bool,
    name: Option<String>,
    netspeed: Option<String>,
}

fn scan(system_dir: &Path, system: Option<&Ini>) -> MpScan {
    let has = |f: &str| system_dir.join(f).is_file();
    let dxmtl = std::fs::read_dir(system_dir).is_ok_and(|d| {
        d.flatten().any(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n.starts_with("dxmtl") && n.ends_with(".u")
        })
    });
    let get = |s: &str, k: &str| system.and_then(|i| i.get(s, k)).map(str::to_owned);
    MpScan {
        present: [has("D3D9Drv.dll"), dxmtl],
        master_ok: system.is_some_and(|i| {
            i.entries()
                .all(|e| !e.value.contains("master0.gamespy.com"))
        }),
        name: get("URL", "Name"),
        netspeed: get("Engine.Player", "ConfiguredInternetSpeed"),
    }
}
const SHORTCUT: &str = "Deus Ex (multiplayer)";

fn patch(id: &str) -> &'static patches::PatchDef {
    PATCHES.iter().find(|p| p.id == id).expect("known patch id")
}

impl App {
    fn mp_state_file(&self) -> PathBuf {
        self.engines_root.with_file_name("multiplayer.txt")
    }

    /// The cached scan of what is already installed; rescanned after any change.
    pub(crate) fn mp_scan(&mut self) -> MpScan {
        if self.mp_scan.is_none() {
            let system = read_ini(&self.paths.system_ini);
            let found = scan(&self.paths.system_dir, system.as_ref());
            if self.mp_options.name.is_empty()
                && let Some(name) = found.name.as_ref().filter(|n| *n != "Player")
            {
                self.mp_options.name = name.clone();
            }
            self.mp_scan = Some(found);
        }
        self.mp_scan.clone().unwrap_or_default()
    }

    fn mp_applied(&self) -> bool {
        self.mp_state_file().is_file()
    }

    fn mp_setup(&mut self) {
        if let Some(problem) = self.mp_options.problem() {
            self.error = Some(problem.into());
            return;
        }
        if let Err(why) = multiplayer::engine_support(&self.active_engine) {
            self.error = Some(why.into());
            return;
        }
        let scan = self.mp_scan();
        let todo: Vec<(&'static patches::PatchDef, PathBuf, PathBuf)> = STEPS
            .iter()
            .map(|id| patch(id))
            .enumerate()
            .filter(|(i, p)| !self.patch_backup(p.id).exists() && !scan.present[*i])
            .map(|(_, p)| p)
            .filter_map(|p| {
                let dest = self.patch_dest(p.source.dest()?);
                Some((p, dest, self.patch_backup(p.id)))
            })
            .collect();
        let (system_ini, user_ini) = (self.paths.system_ini.clone(), self.paths.user_ini.clone());
        let (state, mut options) = (self.mp_state_file(), self.mp_options.clone());
        // A Steam copy of DeusEx.exe only runs when Steam starts it ("Failed to
        // find Steam" otherwise), so its shortcut goes through Steam.
        let steam = self
            .install
            .as_ref()
            .filter(|i| platform::is_steam_install(i))
            .and_then(|_| platform::steam_executable());
        // The shortcut wears the game's icon, not Steam's.
        let icon = self
            .install
            .as_ref()
            .map(|i| i.launch_exe())
            .unwrap_or_default();
        let exe = steam
            .clone()
            .or_else(|| self.install.as_ref().map(|i| i.launch_exe()));
        // Deus Exe keeps its settings in the game folder only with -localdata.
        let localdata = self.paths.system_ini.starts_with(&self.game_root);
        let args = match (steam.is_some(), localdata) {
            (true, true) => format!("-applaunch {} -localdata", platform::STEAM_APP_ID),
            (true, false) => format!("-applaunch {}", platform::STEAM_APP_ID),
            (false, true) => "-localdata".to_owned(),
            (false, false) => String::new(),
        };
        self.start_job("Setting up multiplayer…", move |tx| {
            let log = |line: String| {
                use std::io::Write;
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&state)
                    .and_then(|mut f| f.write_all(line.as_bytes()))
                    .map_err(|e| e.to_string())
            };
            for (p, dest, backup) in todo {
                run_patch_install(p, &dest, &backup, tx).map_err(|e| format!("{}: {e}", p.name))?;
                log(multiplayer::patch_line(p.id))?;
            }
            let mut system = read_ini(&system_ini).ok_or("DeusEx.ini could not be read")?;
            // A missing User.ini is left for the game to create in full.
            let mut user = read_ini(&user_ini);
            if user.is_none() {
                options.medbind.clear();
            }
            let mut scratch = Ini::default();
            let backup = system_ini.with_extension("ini.before-multiplayer");
            if !backup.exists() {
                std::fs::copy(&system_ini, &backup).map_err(|e| e.to_string())?;
            }
            let changes =
                multiplayer::apply(&mut system, user.as_mut().unwrap_or(&mut scratch), &options)?;
            write_ini(&system_ini, &system).map_err(|e| e.to_string())?;
            if let Some(user) = &user {
                write_ini(&user_ini, user).map_err(|e| e.to_string())?;
            }
            log(multiplayer::encode(&changes))?;
            let shortcut = match exe {
                Some(exe) => multiplayer::create_shortcut(&exe, SHORTCUT, &args, &icon)
                    .map_or_else(
                        |e| format!(" No shortcut: {e}"),
                        |()| " Desktop shortcut made.".into(),
                    ),
                None => String::new(),
            };
            Ok(format!("Multiplayer is set up.{shortcut}"))
        });
    }

    fn mp_undo(&mut self) {
        let Ok(text) = std::fs::read_to_string(self.mp_state_file()) else {
            return;
        };
        let (changes, patches) = (
            multiplayer::decode(&text),
            multiplayer::decode_patches(&text),
        );
        let (system_ini, user_ini) = (self.paths.system_ini.clone(), self.paths.user_ini.clone());
        if let Some(mut system) = read_ini(&system_ini) {
            let mut user = read_ini(&user_ini);
            let mut scratch = Ini::default();
            multiplayer::revert(&mut system, user.as_mut().unwrap_or(&mut scratch), &changes);
            let saved = write_ini(&system_ini, &system)
                .and_then(|()| user.as_ref().map_or(Ok(()), |u| write_ini(&user_ini, u)));
            if let Err(e) = saved {
                self.error = Some(format!("Could not restore the ini files: {e}"));
                return;
            }
        }
        for id in patches.iter().rev() {
            if let Some(p) = PATCHES.iter().find(|p| p.id == id) {
                self.error = None;
                self.remove_patch(p);
                if self.error.is_some() {
                    return;
                }
            }
        }
        multiplayer::remove_shortcut(SHORTCUT);
        self.mp_scan = None;
        let _ = std::fs::remove_file(self.mp_state_file());
        self.notice = Some("Multiplayer setup removed; your files are restored.".into());
    }

    pub(crate) fn multiplayer_ui(&mut self, ui: &mut Ui) {
        let found = self.mp_scan();
        let support = multiplayer::engine_support(&self.active_engine);
        let busy = self.job.is_some();
        let applied = self.mp_applied();
        let ours: Vec<bool> = STEPS
            .iter()
            .map(|id| self.patch_backup(id).exists())
            .collect();
        let name = engines::display_name(&self.active_engine);
        let windows = cfg!(windows);
        let missing = (0..STEPS.len())
            .filter(|i| !ours[*i] && !found.present[*i])
            .count()
            + usize::from(!found.master_ok);
        let (mut setup, mut undo) = (false, false);
        let o = &mut self.mp_options;

        panel(ui, "ONE-CLICK MULTIPLAYER", |ui| {
            ui.horizontal(|ui| match &support {
                Ok(()) => {
                    chip(ui, "ORIGINAL ENGINE", GREEN);
                    ui.label(
                        RichText::new("Verified here. Other engines are not supported.")
                            .color(DIM)
                            .size(11.5),
                    );
                }
                Err(_) => chip(ui, &format!("{name}: NOT SUPPORTED").to_uppercase(), AMBER),
            });
            if let Err(why) = support {
                ui.label(RichText::new(why).color(AMBER).size(11.5));
                ui.label(
                    RichText::new("Switch to the original engine under Engines first.")
                        .color(DIM)
                        .size(11.5),
                );
            }
            ui.label(
                RichText::new("Each step below is checked first. Anything you already have is left alone, and Undo only removes what this setup added.")
                    .color(DIM)
                    .size(11.5),
            );
        });

        panel(ui, "CHECKLIST", |ui| {
            let files = |i: usize| -> (&str, Color32) {
                if ours[i] {
                    ("ADDED BY SETUP", PHOS)
                } else if found.present[i] {
                    ("ALREADY INSTALLED", GREEN)
                } else {
                    ("MISSING", AMBER)
                }
            };
            for (i, id) in STEPS.into_iter().enumerate() {
                let p = patch(id);
                step_card(ui, i + 1, p.name, files(i), p.blurb, |ui| {
                    if i == 0 {
                        ui.label(
                            RichText::new(
                                "Pick it under Configuration > Renderer after installing.",
                            )
                            .font(mono(10.0))
                            .color(DIM),
                        );
                    }
                });
            }
            let master = if found.master_ok {
                ("ALREADY SET", GREEN)
            } else {
                ("NEEDS CHANGE", AMBER)
            };
            step_card(
                ui,
                3,
                "Master server",
                master,
                "Replaces master0.gamespy.com in DeusEx.ini with master.333networks.com so the server list works.",
                |ui| {
                    ui.checkbox(&mut o.master, "Switch to master.333networks.com");
                },
            );
            step_card(
                ui,
                4,
                "Player settings",
                ("EDIT BELOW", CYAN),
                "Written to your ini files. Fields start from what you already have.",
                |ui| {
                    row(ui, "Player name", |ui| {
                        ui.add(egui::TextEdit::singleline(&mut o.name).desired_width(180.0));
                    });
                    row(ui, "Net speed", |ui| {
                        ui.add(egui::DragValue::new(&mut o.netspeed).range(2_600..=100_000));
                        if let Some(now) = &found.netspeed {
                            ui.label(
                                RichText::new(format!("now {now}"))
                                    .font(mono(10.0))
                                    .color(DIM),
                            );
                        }
                    });
                    row(ui, "Medkit key", |ui| {
                        ui.add(egui::TextEdit::singleline(&mut o.medbind).desired_width(60.0));
                        ui.label(
                            RichText::new("belt slot 9; empty skips")
                                .font(mono(10.0))
                                .color(DIM),
                        );
                    });
                    if let Some(problem) = o.problem() {
                        ui.label(RichText::new(problem).color(AMBER).size(11.0));
                    }
                },
            );
            let shortcut = if windows {
                ("WINDOWS", CYAN)
            } else {
                ("WINDOWS ONLY", DIM)
            };
            step_card(
                ui,
                5,
                "Desktop shortcut",
                shortcut,
                "Starts the game with -localdata when your settings live in the game folder.",
                |_| {},
            );
        });

        panel(ui, "RUN", |ui| {
            ui.horizontal(|ui| {
                let can = !busy && support.is_ok() && o.problem().is_none() && !applied;
                let label = if applied {
                    "SET UP".to_owned()
                } else if missing == 0 {
                    "APPLY SETTINGS".to_owned()
                } else {
                    format!("SET UP ({missing} TO DO)")
                };
                setup = ui
                    .add_enabled(can, egui::Button::new(RichText::new(label).strong()))
                    .clicked();
                undo = ui
                    .add_enabled(!busy && applied, egui::Button::new("UNDO EVERYTHING"))
                    .clicked();
                if applied {
                    chip(ui, "APPLIED", GREEN);
                }
            });
        });
        if setup {
            self.mp_setup();
        }
        if undo {
            self.mp_undo();
        }
    }
}
