use crate::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Settings,
    Profile,
    Mods,
    DataDirs,
    Downloads,
    Multiplayer,
    Engines,
    Runtimes,
    Editor,
    Shots,
}

#[derive(Clone, Copy)]
pub(crate) enum Pending {
    Mod(&'static catalog::ModEntry),
    Engine(&'static EngineDef),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Borderless,
    Fullscreen,
    Windowed,
}

impl Mode {
    pub(crate) fn from_settings(settings: &Settings) -> Self {
        if settings.borderless {
            Mode::Borderless
        } else if settings.fullscreen {
            Mode::Fullscreen
        } else {
            Mode::Windowed
        }
    }
}

/// Header logo raster size; it is drawn at 280x145 points, so this stays sharp
/// without paying for more pixels every frame.
pub(crate) const LOGO_SIZE: (usize, usize) = (340, 180);
/// Player preview raster size, matching the 232x312 point frame.
pub(crate) const PLAYER_SIZE: [usize; 2] = [232, 312];
pub(crate) const WINDOW_SIZE: [f32; 2] = [1180.0, 800.0];
pub(crate) const FRAME_TIME: std::time::Duration = std::time::Duration::from_millis(40);

pub(crate) struct DirRow {
    pub(crate) dir: String,
    pub(crate) entries: Vec<String>,
    pub(crate) checked: bool,
}

pub(crate) struct App {
    pub(crate) tab: Tab,
    pub(crate) paths: GamePaths,
    pub(crate) install: Option<Install>,
    pub(crate) game_root: PathBuf,
    pub(crate) settings: Settings,
    pub(crate) mode: Mode,
    pub(crate) mods: Vec<InstalledMod>,
    /// Entry point per mod, resolved once per scan instead of every frame.
    pub(crate) mod_exes: Vec<Option<PathBuf>>,
    pub(crate) data_dirs: Vec<DirRow>,
    pub(crate) default_paths: Vec<String>,
    pub(crate) resolutions: Vec<(u32, u32)>,
    pub(crate) custom_resolution: bool,
    pub(crate) renderers: Vec<Renderer>,
    pub(crate) notice: Option<String>,
    pub(crate) error: Option<String>,
    pub(crate) archive_name: String,
    pub(crate) archive_path: String,
    pub(crate) pending_remove: Option<String>,
    pub(crate) job: Option<Job>,
    pub(crate) profile: Option<save::SaveProfile>,
    pub(crate) logo: Mesh,
    pub(crate) logo_texture: TextureHandle,
    pub(crate) logo_time: f32,
    pub(crate) male: Avatar,
    pub(crate) female: Avatar,
    pub(crate) player_time: f32,
    pub(crate) rain: Rain,
    pub(crate) rain_on: bool,
    pub(crate) intro: Option<f64>,
    pub(crate) intro_pending: bool,
    /// The install dialog's "also install the runtimes" box.
    pub(crate) install_runtimes: bool,
    /// Start time and safe flag of a running launch animation.
    pub(crate) launching: Option<(f64, bool)>,
    /// The last session left `Running.ini` behind.
    pub(crate) recovery: bool,
    pub(crate) icon: Option<TextureHandle>,
    pub(crate) options: Options,
    pub(crate) config_path: PathBuf,
    pub(crate) game_path_input: String,
    pub(crate) save_dir_setting: String,
    pub(crate) config_file_setting: String,
    pub(crate) save_path_input: String,
    /// Folder the downloaded engines live in.
    pub(crate) engines_root: PathBuf,
    pub(crate) engine_states: std::collections::HashMap<String, Option<engine_store::Installed>>,
    /// `original` or an engine id; what Launch starts.
    pub(crate) active_engine: String,
    /// A button waiting for a second click (an uninstall).
    pub(crate) confirm: Option<String>,
    /// An install waiting for the user to accept its warning.
    pub(crate) pending: Option<Pending>,
    pub(crate) dgv_output: String,
    pub(crate) dgv_scaling: String,
    pub(crate) dpi_fix: bool,
    pub(crate) mp_options: multiplayer::Options,
    pub(crate) mp_scan: Option<tabs::multiplayer::MpScan>,
    pub(crate) borderless_ok: bool,
    pub(crate) gui_scale_ok: bool,
    /// The desktop's current size, where the platform can report it.
    pub(crate) desktop: Option<(u32, u32)>,
    pub(crate) shots: ShotsState,
    /// Required game files that are missing; empty for a healthy install.
    pub(crate) install_issues: Vec<String>,
    /// Save slots found in the save folder, newest first.
    pub(crate) slots: Vec<save::Slot>,
    pub(crate) upd: selfupdate::State,
    /// The tray icon shown while the game runs.
    pub(crate) tray: Option<tray::Tray>,
}

impl App {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        tray::remember_window(cc);
        let mut options = Options::parse(std::env::args().skip(1));
        options.apply_environment(
            std::env::var_os(ENV_LOCAL_DATA),
            std::env::var_os(ENV_GAME_NAME),
        );

        let config_path = launcher_ini();
        let saved_install =
            load_saved_game_dir(&config_path).and_then(|dir| platform::Install::open(&dir));
        let save_dir_setting = launcher_value(&config_path, "SaveDir").unwrap_or_default();
        let config_file_setting = launcher_value(&config_path, "ConfigFile").unwrap_or_default();

        let (system_dir, documents, install) = match std::env::var_os("DEUSEXE_SYSTEM_DIR") {
            Some(dir) => (PathBuf::from(dir), dirs::document_dir(), None),
            None => match platform::detect_from_exe()
                .or(saved_install)
                .or_else(|| platform::discover(None))
            {
                Some(install) => (
                    install.system_dir.clone(),
                    Some(install.documents_dir.clone()),
                    Some(install),
                ),
                None => {
                    let dir = std::env::current_exe()
                        .ok()
                        .and_then(|p| p.parent().map(Path::to_path_buf))
                        .unwrap_or_else(|| PathBuf::from("."));
                    (dir, dirs::document_dir(), None)
                }
            },
        };
        let mut paths = GamePaths::resolve(&system_dir, documents.as_deref(), &options);
        if !config_file_setting.trim().is_empty() {
            paths.system_ini = PathBuf::from(config_file_setting.trim());
        }
        let game_root = install
            .as_ref()
            .map(|i| i.game_root.clone())
            .unwrap_or_else(|| paths.game_root.clone());

        let settings = load_settings(&paths);
        let mode = Mode::from_settings(&settings);
        let mods = modkit::scan(&game_root);
        let mod_exes = mods.iter().map(|m| mod_executable(&m.path)).collect();
        let (data_dirs, default_paths) = load_data_dirs(&paths, &game_root);
        let mut resolutions = display_resolutions();
        let custom_resolution = !resolutions.contains(&(settings.res_x, settings.res_y));
        if custom_resolution {
            resolutions.push((settings.res_x, settings.res_y));
            resolutions.sort_by_key(|(w, h)| (*w, *h));
        }
        let renderer_list = renderer_choices(&paths.system_dir, &settings.renderer);

        install_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx);
        let game_path_input = install
            .as_ref()
            .map(|i| i.game_root.display().to_string())
            .unwrap_or_default();
        let tab = match std::env::var("DEUSEXE_TAB").as_deref() {
            Ok("profile") => Tab::Profile,
            Ok("mods") => Tab::Mods,
            Ok("data") | Ok("datadirs") => Tab::DataDirs,
            Ok("downloads") => Tab::Downloads,
            Ok("multiplayer") => Tab::Multiplayer,
            Ok("engines") => Tab::Engines,
            Ok("runtimes") => Tab::Runtimes,
            Ok("editor") => Tab::Editor,
            Ok("shots") => Tab::Shots,
            _ => Tab::Settings,
        };
        let save_dir = (!save_dir_setting.is_empty()).then(|| PathBuf::from(&save_dir_setting));
        let profile = load_latest_profile(&paths, &game_root, save_dir.as_deref());
        let config_path_for_dgv = config_path.clone();
        let borderless_ok = install
            .as_ref()
            .is_some_and(|i| exe_supports_borderless(&i.executable));
        let gui_scale_ok = install
            .as_ref()
            .is_some_and(|i| exe_supports_gui_scale(&i.executable));
        let engines_root = config_path.with_file_name("engines");
        let engine_states = tabs::engines::scan_engines(
            &engines_root,
            install.as_ref().map(|i| i.system_dir.as_path()),
        );
        let active_engine = launcher_value(&config_path, "Engine")
            .filter(|id| id == engines::ORIGINAL || engines::def(id).is_some())
            .unwrap_or_else(|| engines::ORIGINAL.to_owned());
        let install_issues = if install.is_some() {
            missing_files(&game_root)
        } else {
            Vec::new()
        };
        let slots = save::slots(
            &save_dir
                .clone()
                .unwrap_or_else(|| paths.data_dir_or_game_root().join("Save")),
        );
        let save_path_input = profile
            .as_ref()
            .map(|p| p.path.display().to_string())
            .unwrap_or_default();
        let logo = Mesh::from_json(LOGO_JSON);
        let recovery = crashed_last_time(&paths.system_dir);
        let intro_pending = true;
        let rain_on = launcher_value(&config_path, "Rain").as_deref() != Some("0")
            && std::env::var_os("DEUSEXE_NO_RAIN").is_none();
        let logo_texture = cc.egui_ctx.load_texture(
            "dxlogo",
            logo.render_chrome(0.0, LOGO_SIZE.0, LOGO_SIZE.1),
            TextureOptions::LINEAR,
        );
        let icon = decode_texture_opt(&cc.egui_ctx, "icon", ICON);

        let dgv_unset = launcher_value(&config_path_for_dgv, "DgvOutput").is_none();
        let dgv_output = launcher_value(&config_path_for_dgv, "DgvOutput")
            .unwrap_or_else(|| "d3d12_fl12_0".into());
        let dgv_scaling = launcher_value(&config_path_for_dgv, "DgvScaling")
            .unwrap_or_else(|| "stretched_ar".into());
        if dgv_unset && deusexe_modkit::wrapper::conf_path(&paths.system_dir).is_file() {
            let _ = deusexe_modkit::wrapper::apply(&paths.system_dir, &dgv_output, &dgv_scaling);
        }

        let mut app = Self {
            tab,
            paths,
            install,
            game_root,
            settings,
            mode,
            mods,
            mod_exes,
            data_dirs,
            default_paths,
            resolutions,
            custom_resolution,
            renderers: renderer_list,
            notice: None,
            error: None,
            archive_name: String::new(),
            archive_path: String::new(),
            pending_remove: None,
            job: None,
            profile,
            logo,
            logo_texture,
            logo_time: 0.0,
            male: Avatar::new("player-male", PLAYER_MALE_JSON, PLAYER_MALE_ATLAS),
            female: Avatar::new("player-female", PLAYER_FEMALE_JSON, PLAYER_FEMALE_ATLAS),
            player_time: 0.0,
            rain: Rain::new(WINDOW_SIZE[0], WINDOW_SIZE[1]),
            rain_on,
            intro: None,
            intro_pending,
            install_runtimes: true,
            launching: None,
            recovery,
            icon,
            options,
            config_path,
            game_path_input,
            save_dir_setting,
            config_file_setting,
            save_path_input,
            engine_states,
            engines_root,
            active_engine,
            confirm: None,
            pending: None,
            dgv_output,
            dgv_scaling,
            borderless_ok,
            gui_scale_ok,
            dpi_fix: launcher_value(&config_path_for_dgv, "DpiFix").is_none_or(|v| v != "0"),
            mp_options: multiplayer::Options::default(),
            mp_scan: None,
            desktop: desktop_size(),
            shots: ShotsState::default(),
            install_issues,
            slots,
            upd: selfupdate::State::start(),
            tray: None,
        };
        #[cfg(windows)]
        if dgv_unset
            && app.install.is_some()
            && !deusexe_modkit::wrapper::conf_path(&app.paths.system_dir).is_file()
        {
            app.install_wrapper();
        }
        app
    }

    pub(crate) fn apply_game_dir(&mut self) {
        let path = PathBuf::from(self.game_path_input.trim());
        let Some(install) = platform::Install::open(&path) else {
            self.error = Some(format!(
                "'{}' is not a Deus Ex install (expected System\\DeusEx.exe).",
                path.display()
            ));
            return;
        };
        self.paths = GamePaths::resolve(
            &install.system_dir,
            Some(&install.documents_dir),
            &self.options,
        );
        self.game_root = install.game_root.clone();
        self.settings = load_settings(&self.paths);
        self.mode = Mode::from_settings(&self.settings);
        self.game_path_input = install.game_root.display().to_string();
        self.borderless_ok = exe_supports_borderless(&install.executable);
        self.gui_scale_ok = exe_supports_gui_scale(&install.executable);
        self.install = Some(install);
        self.install_issues = missing_files(&self.game_root);
        self.refresh_mods();
        self.refresh_engines();
        self.refresh_data_dirs();
        self.reload_profile();
        if let Err(error) = save_launcher_dir(&self.config_path, &self.game_root) {
            self.error = Some(format!("Game found, but could not save it: {error}"));
        } else {
            self.notice = Some(format!("Using game folder {}.", self.game_root.display()));
            self.error = None;
        }
    }

    pub(crate) fn locate_ui(&mut self, ui: &mut Ui) {
        let mut apply = false;
        panel(ui, "GAME INSTALLATION", |ui| {
            ui.label(
                RichText::new(
                    "Point this at the folder containing System\\DeusEx.exe. Steam is optional.",
                )
                .color(DIM)
                .size(11.0),
            );
            row(ui, "Game folder", |ui| {
                path_field(
                    ui,
                    "game_dir",
                    &mut self.game_path_input,
                    "folder containing System",
                    Pick::Folder,
                    520.0,
                );
                if ui.button("USE THIS FOLDER").clicked() {
                    apply = true;
                }
            });
        });
        if apply {
            self.apply_game_dir();
        }
    }

    pub(crate) fn refresh_mods(&mut self) {
        self.mods = modkit::scan(&self.game_root);
        self.mod_exes = self.mods.iter().map(|m| mod_executable(&m.path)).collect();
    }

    /// The folder holding saves: the user's override, the newest save's
    /// folder, or the default, falling back to the data dir if it is missing.
    pub(crate) fn save_folder(&self) -> PathBuf {
        let dir = if !self.save_dir_setting.is_empty() {
            PathBuf::from(&self.save_dir_setting)
        } else if let Some(profile) = &self.profile {
            profile
                .path
                .parent()
                .unwrap_or(Path::new("."))
                .to_path_buf()
        } else {
            self.paths.data_dir_or_game_root().join("Save")
        };
        if dir.exists() {
            dir
        } else {
            self.paths.data_dir_or_game_root().to_path_buf()
        }
    }

    pub(crate) fn reload_profile(&mut self) {
        let override_dir =
            (!self.save_dir_setting.is_empty()).then(|| PathBuf::from(&self.save_dir_setting));
        self.profile = load_latest_profile(&self.paths, &self.game_root, override_dir.as_deref());
        self.slots = save::slots(&self.save_folder());
    }

    pub(crate) fn refresh_data_dirs(&mut self) {
        let (rows, defaults) = load_data_dirs(&self.paths, &self.game_root);
        self.data_dirs = rows;
        self.default_paths = defaults;
    }

    /// Copies the picked window mode into the settings that get written.
    pub(crate) fn sync_mode(&mut self) {
        self.settings.borderless = self.mode == Mode::Borderless;
        self.settings.fullscreen = self.mode == Mode::Fullscreen;
    }

    pub(crate) fn save_settings(&mut self) {
        self.sync_mode();
        let replacement = self.borderless_ok;
        if let Some(install) = &self.install
            && let Some(error) = install
                .game_exes()
                .iter()
                .find_map(|exe| display_fix::set_dpi_aware(exe, self.dpi_fix).err())
        {
            eprintln!("could not set the display compatibility flag: {error}");
        }
        let stock_borderless = !replacement && self.settings.borderless;
        match persist(
            &self.paths,
            &self.game_root,
            &self.config_file_setting,
            &self.settings,
            &self.active_engine,
            replacement,
        ) {
            Ok(()) => {
                self.error = None;
                self.notice = Some(if stock_borderless {
                    "Settings saved. This DeusEx.exe has no borderless mode, so fullscreen at the same size was used.".into()
                } else {
                    "Settings saved.".into()
                });
            }
            Err(error) => {
                self.notice = None;
                self.error = Some(format!("Could not save settings: {error}"));
            }
        }
    }

    /// Breadcrumb prompt, page title and the rotating logo.
    pub(crate) fn header(&mut self, ui: &mut Ui) {
        let (name, blurb) = match self.tab {
            Tab::Settings => ("Configuration", "Display, input fixes, audio and timing."),
            Tab::Profile => (
                "Subject profile",
                "Newest save: character, augmentations, skills.",
            ),
            Tab::Mods => ("Mods", "Installed mods, the active one, archive installs."),
            Tab::DataDirs => (
                "Data directories",
                "Package search paths and .int overrides.",
            ),
            Tab::Downloads => ("Downloader", "Popular ModDB releases, installed for you."),
            Tab::Multiplayer => ("Multiplayer", "One-click setup for online play."),
            Tab::Engines => (
                "Engines",
                "Choose what runs the game; install or remove engines.",
            ),
            Tab::Runtimes => (
                "Runtimes",
                "Visual C++ and DirectX libraries games and mods need.",
            ),
            Tab::Editor => ("Map editor", "DeusEdix: build and test your own maps."),
            Tab::Shots => ("Screenshots", "Pictures taken in game."),
        };
        let path = match self.tab {
            Tab::Settings => "settings",
            Tab::Profile => "profile",
            Tab::Mods => "mods",
            Tab::DataDirs => "data",
            Tab::Downloads => "downloads",
            Tab::Multiplayer => "multiplayer",
            Tab::Engines => "engines",
            Tab::Runtimes => "runtimes",
            Tab::Editor => "editor",
            Tab::Shots => "shots",
        };
        let cursor = if ((self.logo_time * 1.6) as u32).is_multiple_of(2) {
            "_"
        } else {
            " "
        };
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(format!("deusex@rewritten:~/{path}${cursor}"))
                        .font(mono(11.0))
                        .color(PHOS),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(name.to_uppercase())
                        .font(heading_font(24.0))
                        .color(TEXT),
                );
                ui.label(RichText::new(blurb).color(DIM).size(11.5));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                links::links_menu(ui);
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(190.0, 100.0), egui::Sense::hover());
                ui.painter().image(
                    self.logo_texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            });
        });
        ui.add_space(4.0);
        ui.separator();
    }

    /// One terminal line: the running job, the last notice or the last error.
    pub(crate) fn status_ui(&mut self, ui: &mut Ui) {
        if let Some(job) = &self.job {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(format!("[ .. ] {}", job.label)).color(CYAN));
            });
            if let Some(progress) = job.progress {
                ui.add(
                    egui::ProgressBar::new(progress)
                        .desired_width(ui.available_width())
                        .fill(PHOS)
                        .text(format!("{:.0}%", progress * 100.0)),
                );
            }
        }
        if let Some(notice) = &self.notice {
            ui.label(RichText::new(format!("[ OK ] {notice}")).color(PHOS));
        }
        if let Some(error) = &self.error {
            ui.label(RichText::new(format!("[FAIL] {error}")).color(RED));
        }
        if self.recovery {
            self.recovery_ui(ui);
        }
    }

    fn recovery_ui(&mut self, ui: &mut Ui) {
        egui::Frame::new()
            .fill(Color32::from_rgba_unmultiplied(255, 86, 110, 22))
            .stroke(Stroke::new(1.0f32, RED))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("RECOVERY: the last session did not exit cleanly.")
                        .color(RED)
                        .strong(),
                );
                let advice = "Try safe mode, or reset the config files (kept as .bak).";
                let note = last_run_note(&self.config_path)
                    .map_or(advice.to_owned(), |n| format!("{n} {advice}"));
                ui.label(RichText::new(note).color(DIM).size(11.0));
                ui.horizontal(|ui| {
                    if ui.button("LAUNCH SAFE MODE").clicked() {
                        self.begin_launch(ui.ctx(), true);
                        self.dismiss_recovery();
                    }
                    if ui.button("RESET CONFIG").clicked() {
                        self.reset_config();
                    }
                    if ui.button("DISMISS").clicked() {
                        self.dismiss_recovery();
                    }
                });
            });
    }
}

pub(crate) fn decode_texture_opt(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
) -> Option<TextureHandle> {
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let pixels = image
        .pixels()
        .map(|p| egui::Color32::from_rgba_unmultiplied(p.0[0], p.0[1], p.0[2], p.0[3]))
        .collect();
    Some(ctx.load_texture(
        name,
        egui::ColorImage { size, pixels },
        TextureOptions::LINEAR,
    ))
}

impl App {
    /// The warning shown before an install; the install starts only on accept.
    pub(crate) fn pending_dialog(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending else {
            return;
        };
        let (title, name, mut lines): (&str, &str, Vec<String>) = match pending {
            Pending::Mod(entry) => (
                "INSTALL MOD",
                entry.name,
                vec![
                    "This mod was made by other people. It may be outdated or deprecated, may have install problems, and may not run on your setup. Use it at your own discretion.".into(),
                ],
            ),
            Pending::Engine(def) => (
                "EXPERIMENTAL ENGINE",
                def.name,
                vec![
                    "This is an experimental Rust rewrite of the engine with a lot of AI involvement. Use it at your own discretion.".into(),
                ],
            ),
        };
        if let Pending::Mod(_) = pending
            && self.active_engine != engines::ORIGINAL
        {
            lines.push(format!(
                "Mods are made for the original engine. They are not verified with {}.",
                engines::display_name(&self.active_engine)
            ));
        }
        let offer = match pending {
            Pending::Mod(entry) => crate::tabs::runtimes::offer_for(entry.id),
            Pending::Engine(def) => crate::tabs::runtimes::offer_for(def.id),
        };
        let mut accept = false;
        let mut cancel = false;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(RichText::new(name).strong().size(15.0));
                for line in &lines {
                    ui.add_space(4.0);
                    ui.label(RichText::new(line).color(AMBER).size(12.5));
                }
                if offer {
                    ui.add_space(6.0);
                    ui.checkbox(
                        &mut self.install_runtimes,
                        "Also install the Microsoft Visual C++ runtimes it needs (recommended; Windows asks permission)",
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    accept = ui.button("INSTALL ANYWAY").clicked();
                    cancel = ui.button("CANCEL").clicked();
                });
            });
        if accept || cancel {
            self.pending = None;
        }
        if accept {
            match pending {
                Pending::Mod(entry) => self.install_catalog_entry(entry),
                Pending::Engine(def) => self.install_engine(def),
            }
        }
    }
}

/// Every renderer the game's `.int` files list, plus the one currently set,
/// so a renderer installed later shows up and a configured one never vanishes.
pub(crate) fn renderer_choices(system_dir: &Path, current: &str) -> Vec<Renderer> {
    let mut list = renderers::discover(system_dir);
    if !list.iter().any(|r| r.class.eq_ignore_ascii_case(current)) {
        list.push(Renderer {
            class: current.to_owned(),
            caption: current.to_owned(),
        });
    }
    list
}
