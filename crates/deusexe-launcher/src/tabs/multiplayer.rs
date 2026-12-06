use crate::*;
use patches::PATCHES;
use tabs::patches::run_patch_install;

/// Patches the setup installs, in order: renderer, mod, game executable.
const STEPS: [&str; 3] = ["cwdohnal-d3d9", "dxmtl", "deusexemodern"];
const SHORTCUT: &str = "Deus Ex (multiplayer)";

fn patch(id: &str) -> &'static patches::PatchDef {
    PATCHES.iter().find(|p| p.id == id).expect("known patch id")
}

impl App {
    fn mp_state_file(&self) -> PathBuf {
        self.engines_root.with_file_name("multiplayer.txt")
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
        let todo: Vec<(&'static patches::PatchDef, PathBuf, PathBuf)> = STEPS
            .iter()
            .map(|id| patch(id))
            .filter(|p| !self.patch_backup(p.id).exists())
            .filter_map(|p| {
                let dest = self.patch_dest(p.source.dest()?);
                Some((p, dest, self.patch_backup(p.id)))
            })
            .collect();
        let (system_ini, user_ini) = (self.paths.system_ini.clone(), self.paths.user_ini.clone());
        let (state, mut options) = (self.mp_state_file(), self.mp_options.clone());
        let exe = self.install.as_ref().map(|i| i.executable.clone());
        // Deus Exe keeps its settings in the game folder only with -localdata.
        let args = if self.paths.system_ini.starts_with(&self.game_root) {
            "-localdata"
        } else {
            ""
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
                Some(exe) => multiplayer::create_shortcut(&exe, SHORTCUT, args).map_or_else(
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
        let _ = std::fs::remove_file(self.mp_state_file());
        self.notice = Some("Multiplayer setup removed; your files are restored.".into());
    }

    pub(crate) fn multiplayer_ui(&mut self, ui: &mut Ui) {
        let support = multiplayer::engine_support(&self.active_engine);
        let busy = self.job.is_some();
        let applied = self.mp_applied();
        let done: Vec<bool> = STEPS
            .iter()
            .map(|id| self.patch_backup(id).exists())
            .collect();
        let name = engines::display_name(&self.active_engine);
        let (mut setup, mut undo) = (false, false);
        let o = &mut self.mp_options;
        panel(ui, "ONE-CLICK MULTIPLAYER", |ui| {
            if let Err(why) = support {
                ui.label(
                    RichText::new(format!(
                        "Not available on {}: {why} Switch to the original engine under Engines.",
                        name
                    ))
                    .color(AMBER)
                    .size(12.0),
                );
            } else {
                ui.label(
                    RichText::new(
                        "Verified with the original engine only. Other engines are not supported.",
                    )
                    .font(mono(10.0))
                    .color(DIM),
                );
            }
            ui.add_space(4.0);
            for (id, done) in STEPS.into_iter().zip(&done) {
                let p = patch(id);
                ui.horizontal(|ui| {
                    let (mark, color) = if *done { ("[x]", PHOS) } else { ("[ ]", DIM) };
                    ui.label(RichText::new(mark).font(mono(11.0)).color(color));
                    ui.label(RichText::new(p.name).color(TEXT).size(13.0));
                });
                ui.label(RichText::new(p.blurb).color(DIM).size(11.0));
            }
            ui.add_space(6.0);
            ui.checkbox(
                &mut o.master,
                "Use the 333networks master server (replaces master0.gamespy.com in DeusEx.ini)",
            );
            ui.horizontal(|ui| {
                ui.label("Player name");
                ui.add(egui::TextEdit::singleline(&mut o.name).desired_width(160.0));
                ui.label("Net speed");
                ui.add(egui::DragValue::new(&mut o.netspeed).range(2_600..=100_000));
                ui.label("Medkit key");
                ui.add(egui::TextEdit::singleline(&mut o.medbind).desired_width(50.0));
            });
            ui.label(
                RichText::new(
                    "The medkit key uses a belt-slot-9 bind in multiplayer; leave it empty to skip. \
                     A desktop shortcut that starts the game with -localdata is made on Windows.",
                )
                .font(mono(10.0))
                .color(DIM),
            );
            if let Some(problem) = o.problem() {
                ui.label(RichText::new(problem).color(AMBER).size(11.0));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let can = !busy && support.is_ok() && o.problem().is_none();
                if ui
                    .add_enabled(
                        can,
                        egui::Button::new(RichText::new("SET UP MULTIPLAYER").strong()),
                    )
                    .clicked()
                {
                    setup = true;
                }
                if ui
                    .add_enabled(!busy && applied, egui::Button::new("UNDO EVERYTHING"))
                    .clicked()
                {
                    undo = true;
                }
                if applied {
                    ui.label(RichText::new("APPLIED").font(mono(10.0)).color(PHOS));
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
