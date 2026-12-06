#![cfg_attr(windows, windows_subsystem = "windows")]

mod dxsave;
mod model;
mod save;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use deusexe_core::cli::{ENV_GAME_NAME, ENV_LOCAL_DATA, Options};
use deusexe_core::datadirs;
use deusexe_core::dxvk;
use deusexe_core::ini::Ini;
use deusexe_core::paths::GamePaths;
use deusexe_core::renderers::{self, Renderer};
use deusexe_core::settings::{MAX_GUI_SCALE, Settings};
use deusexe_modkit::{catalog, download, mods as modkit, mods::InstalledMod};
use deusexe_platform::{self as platform, Install};
use eframe::egui::{
    self, Align, Color32, FontId, Layout, RichText, Stroke, TextureHandle, TextureOptions, Ui,
};
use model::Mesh;

const ICON: &[u8] = include_bytes!("../assets/icon.png");
const HERO: &[u8] = include_bytes!("../assets/hero.jpg");
const LOGO_JSON: &str = include_str!("../assets/dxlogo/geometry.json");
const PLAYER_MALE_JSON: &str = include_str!("../assets/player/male.json");
const PLAYER_MALE_ATLAS: &[u8] = include_bytes!("../assets/player/male_atlas.png");
const PLAYER_FEMALE_JSON: &str = include_str!("../assets/player/female.json");
const PLAYER_FEMALE_ATLAS: &[u8] = include_bytes!("../assets/player/female_atlas.png");
const RAJDHANI: &[u8] = include_bytes!("../assets/fonts/Rajdhani-Medium.ttf");
const CHAKRA: &[u8] = include_bytes!("../assets/fonts/ChakraPetch-Medium.ttf");
const ORBITRON: &[u8] = include_bytes!("../assets/fonts/Orbitron[wght].ttf");

const BG: Color32 = Color32::from_rgb(5, 9, 14);
const PANEL: Color32 = Color32::from_rgb(13, 22, 30);
const PANEL_2: Color32 = Color32::from_rgb(17, 29, 39);
const LINE: Color32 = Color32::from_rgb(44, 74, 94);
const TEXT: Color32 = Color32::from_rgb(195, 209, 220);
const DIM: Color32 = Color32::from_rgb(120, 142, 158);
const CYAN: Color32 = Color32::from_rgb(111, 183, 212);
const AMBER: Color32 = Color32::from_rgb(216, 163, 74);
const GREEN: Color32 = Color32::from_rgb(127, 191, 152);
const RED: Color32 = Color32::from_rgb(207, 107, 107);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Settings,
    Profile,
    Mods,
    DataDirs,
    Downloads,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Borderless,
    Fullscreen,
    Windowed,
}

struct DirRow {
    dir: String,
    entries: Vec<String>,
    checked: bool,
}

enum JobMsg {
    Progress(f32),
    Done(Result<String, String>),
}

struct Job {
    rx: Receiver<JobMsg>,
    label: String,
    progress: Option<f32>,
}

struct App {
    tab: Tab,
    paths: GamePaths,
    install: Option<Install>,
    game_root: PathBuf,
    settings: Settings,
    mode: Mode,
    mods: Vec<InstalledMod>,
    data_dirs: Vec<DirRow>,
    default_paths: Vec<String>,
    resolutions: Vec<(u32, u32)>,
    custom_resolution: bool,
    renderers: Vec<Renderer>,
    notice: Option<String>,
    error: Option<String>,
    archive_name: String,
    archive_path: String,
    pending_remove: Option<String>,
    job: Option<Job>,
    profile: Option<save::SaveProfile>,
    logo: Mesh,
    logo_texture: TextureHandle,
    logo_time: f32,
    player_male: Mesh,
    player_female: Mesh,
    player_male_texture: TextureHandle,
    player_female_texture: TextureHandle,
    player_time: f32,
    background: TextureHandle,
    icon: Option<TextureHandle>,
    options: Options,
    config_path: PathBuf,
    game_path_input: String,
    save_dir_setting: String,
    config_file_setting: String,
    save_path_input: String,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut options = Options::parse(std::env::args().skip(1));
        options.apply_environment(
            std::env::var_os(ENV_LOCAL_DATA),
            std::env::var_os(ENV_GAME_NAME),
        );

        let config_path = dirs::config_dir()
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(Path::to_path_buf))
            })
            .unwrap_or_else(|| PathBuf::from("."))
            .join("DeusExe")
            .join("launcher.ini");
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
        let paths = GamePaths::resolve(&system_dir, documents.as_deref(), &options);
        let game_root = install
            .as_ref()
            .map(|i| i.game_root.clone())
            .unwrap_or_else(|| paths.game_root.clone());

        let settings = load_settings(&paths);
        let mode = if settings.borderless {
            Mode::Borderless
        } else if settings.fullscreen {
            Mode::Fullscreen
        } else {
            Mode::Windowed
        };
        let mods = modkit::scan(&game_root);
        let (data_dirs, default_paths) = load_data_dirs(&paths, &game_root);
        let mut resolutions = display_resolutions();
        if !resolutions.contains(&(settings.res_x, settings.res_y)) {
            resolutions.push((settings.res_x, settings.res_y));
            resolutions.sort_by_key(|(w, h)| (*w, *h));
        }
        let custom_resolution = !resolutions.contains(&(settings.res_x, settings.res_y));
        let mut renderer_list = renderers::discover(&sys(&paths));
        if !renderer_list
            .iter()
            .any(|r| r.class.eq_ignore_ascii_case(&settings.renderer))
        {
            renderer_list.push(Renderer {
                class: settings.renderer.clone(),
                caption: settings.renderer.clone(),
            });
        }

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
            _ => Tab::Settings,
        };
        let profile = load_latest_profile(
            &paths,
            &game_root,
            (!save_dir_setting.is_empty())
                .then(|| PathBuf::from(&save_dir_setting))
                .as_deref(),
        );
        let save_path_input = profile
            .as_ref()
            .map(|p| p.path.display().to_string())
            .unwrap_or_default();
        let logo = Mesh::from_json(LOGO_JSON);
        let logo_texture =
            cc.egui_ctx
                .load_texture("dxlogo", logo.render(0.0, 460, 230), TextureOptions::LINEAR);
        let player_male = Mesh::from_json_with_texture(PLAYER_MALE_JSON, PLAYER_MALE_ATLAS);
        let player_female = Mesh::from_json_with_texture(PLAYER_FEMALE_JSON, PLAYER_FEMALE_ATLAS);
        let player_male_texture = cc.egui_ctx.load_texture(
            "player-male",
            player_male.render(std::f32::consts::PI, 300, 420),
            TextureOptions::LINEAR,
        );
        let player_female_texture = cc.egui_ctx.load_texture(
            "player-female",
            player_female.render(std::f32::consts::PI, 300, 420),
            TextureOptions::LINEAR,
        );
        let background = decode_texture(&cc.egui_ctx, "backdrop", HERO);
        let icon = decode_texture_opt(&cc.egui_ctx, "icon", ICON);

        Self {
            tab,
            paths,
            install,
            game_root,
            settings,
            mode,
            mods,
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
            player_male,
            player_female,
            player_male_texture,
            player_female_texture,
            player_time: 0.0,
            background,
            icon,
            options,
            config_path,
            game_path_input,
            save_dir_setting,
            config_file_setting,
            save_path_input,
        }
    }

    fn apply_game_dir(&mut self) {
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
        self.mode = if self.settings.borderless {
            Mode::Borderless
        } else if self.settings.fullscreen {
            Mode::Fullscreen
        } else {
            Mode::Windowed
        };
        self.game_path_input = install.game_root.display().to_string();
        self.install = Some(install);
        self.refresh_mods();
        self.refresh_data_dirs();
        self.profile = load_latest_profile(
            &self.paths,
            &self.game_root,
            (!self.save_dir_setting.is_empty())
                .then(|| PathBuf::from(&self.save_dir_setting))
                .as_deref(),
        );
        if let Err(error) = save_launcher_dir(&self.config_path, &self.game_root) {
            self.error = Some(format!("Game found, but could not save it: {error}"));
        } else {
            self.notice = Some(format!("Using game folder {}.", self.game_root.display()));
            self.error = None;
        }
    }

    fn locate_ui(&mut self, ui: &mut Ui) {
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
                ui.add(egui::TextEdit::singleline(&mut self.game_path_input).desired_width(460.0));
                if ui.button("USE THIS FOLDER").clicked() {
                    apply = true;
                }
            });
        });
        if apply {
            self.apply_game_dir();
        }
    }

    fn refresh_mods(&mut self) {
        self.mods = modkit::scan(&self.game_root);
    }

    fn refresh_data_dirs(&mut self) {
        let (rows, defaults) = load_data_dirs(&self.paths, &self.game_root);
        self.data_dirs = rows;
        self.default_paths = defaults;
    }

    fn save_settings(&mut self) {
        self.settings.borderless = self.mode == Mode::Borderless;
        self.settings.fullscreen = self.mode == Mode::Fullscreen;
        self.settings.active_mod = self.active_mod_setting();
        match persist(&self.paths, &self.settings) {
            Ok(()) => {
                self.error = None;
                self.notice = Some("Settings saved.".into());
            }
            Err(error) => {
                self.notice = None;
                self.error = Some(format!("Could not save settings: {error}"));
            }
        }
    }

    fn active_mod_setting(&self) -> String {
        self.settings.active_mod.clone()
    }

    fn start_job(
        &mut self,
        label: impl Into<String>,
        work: impl FnOnce(&std::sync::mpsc::Sender<JobMsg>) -> Result<String, String> + Send + 'static,
    ) {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = work(&tx);
            let _ = tx.send(JobMsg::Done(result));
        });
        self.job = Some(Job {
            rx,
            label: label.into(),
            progress: None,
        });
    }

    fn poll_job(&mut self, ctx: &egui::Context) {
        let Some(mut job) = self.job.take() else {
            return;
        };
        match job.rx.try_recv() {
            Ok(JobMsg::Progress(value)) => {
                job.progress = Some(value.clamp(0.0, 1.0));
                self.job = Some(job);
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
            Ok(JobMsg::Done(Ok(message))) => {
                self.notice = Some(message);
                self.error = None;
                self.refresh_mods();
            }
            Ok(JobMsg::Done(Err(error))) => {
                self.error = Some(error);
                self.notice = None;
            }
            Err(TryRecvError::Empty) => {
                self.job = Some(job);
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
            Err(TryRecvError::Disconnected) => {
                self.error = Some("Installer stopped unexpectedly.".into());
            }
        }
    }

    fn launch_game(&mut self) {
        let Some(install) = &self.install else {
            self.error = Some("No Deus Ex install found. Set DEUSEX_DIR.".into());
            return;
        };
        #[cfg(windows)]
        {
            let mod_launch = mod_launcher(&install.game_root, &self.settings.active_mod);
            if let Some(launch) = mod_launch {
                let result = std::process::Command::new(&launch)
                    .current_dir(launch.parent().unwrap_or(&install.game_root))
                    .spawn();
                return match result {
                    Ok(_) => {
                        self.error = None;
                        self.notice = Some(format!("Started {}.", launch.display()));
                    }
                    Err(error) => {
                        self.notice = None;
                        self.error =
                            Some(format!("Could not launch {}: {error}", launch.display()));
                    }
                };
            }
            let steam = platform::is_steam_install(install);
            let result = if steam {
                let mut command = if let Some(steam_exe) = platform::steam_executable() {
                    let mut command = std::process::Command::new(steam_exe);
                    command.args(["-applaunch", platform::STEAM_APP_ID]);
                    command
                } else {
                    let mut command = std::process::Command::new("cmd");
                    command.args(["/C", "start", "", "steam://rungameid/6910"]);
                    command
                };
                if !self.settings.active_mod.is_empty() {
                    command.arg("-gamename").arg(&self.settings.active_mod);
                }
                command.spawn()
            } else {
                let mut command = std::process::Command::new(&install.executable);
                command.current_dir(&install.system_dir);
                if !self.settings.active_mod.is_empty() {
                    command.arg("-gamename").arg(&self.settings.active_mod);
                }
                command.spawn()
            };
            match result {
                Ok(_) if steam => {
                    self.error = None;
                    self.notice = Some("Starting Deus Ex through Steam.".into());
                }
                Ok(_) => {
                    self.error = None;
                    self.notice = Some("Game started.".into());
                }
                Err(error) => {
                    self.notice = None;
                    self.error = Some(format!("Could not launch: {error}"));
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = install;
            self.error = Some("Launching the game is Windows-only.".into());
        }
    }

    fn open_folder(&mut self, path: &Path) {
        #[cfg(windows)]
        let result = std::process::Command::new("explorer").arg(path).spawn();
        #[cfg(target_os = "macos")]
        let result = std::process::Command::new("open").arg(path).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let result = std::process::Command::new("xdg-open").arg(path).spawn();
        match result {
            Ok(_) => self.notice = Some(format!("Opened {}.", path.display())),
            Err(error) => self.error = Some(format!("Could not open folder: {error}")),
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("DEUS EX // LAUNCHER").size(10.0).color(AMBER));
                ui.label(
                    RichText::new(match self.tab {
                        Tab::Settings => "Configuration",
                        Tab::Profile => "Profile",
                        Tab::Mods => "Mods",
                        Tab::DataDirs => "Data directories",
                        Tab::Downloads => "Downloader",
                    })
                    .size(28.0)
                    .strong()
                    .color(Color32::from_rgb(237, 246, 251)),
                );
                ui.label(
                    RichText::new(match self.tab {
                        Tab::Settings => "Every option from the original Deus Exe, native.",
                        Tab::Profile => "Newest save, character and stats.",
                        Tab::Mods => "Installed mods, active mod and archive installs.",
                        Tab::DataDirs => "Package search paths and .int overrides.",
                        Tab::Downloads => "Popular ModDB releases, installed automatically.",
                    })
                    .size(13.0)
                    .color(DIM),
                );
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("LAUNCH GAME").size(12.0).strong().color(BG),
                        )
                        .fill(AMBER)
                        .min_size(egui::vec2(160.0, 34.0)),
                    )
                    .clicked()
                {
                    self.launch_game();
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let size = egui::vec2(280.0, 145.0);
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                ui.painter().image(
                    self.logo_texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            });
        });
        ui.add_space(10.0);
        ui.separator();
    }

    fn settings_ui(&mut self, ui: &mut Ui) {
        panel(ui, "FOLDERS", |ui| {
            row(ui, "Save folder", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.save_dir_setting)
                        .desired_width(380.0)
                        .hint_text("default: Documents\\Deus Ex\\Save"),
                );
            });
            row(ui, "Config file", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.config_file_setting)
                        .desired_width(380.0)
                        .hint_text("default: game System\\DeusEx.ini"),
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
                    let dir = if dir.exists() {
                        dir
                    } else {
                        self.paths.data_dir_or_game_root().to_path_buf()
                    };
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
            row(ui, "Resolution", |ui| {
                let current = format!("{}x{}", self.settings.res_x, self.settings.res_y);
                egui::ComboBox::from_id_salt("resolution")
                    .width(230.0)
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
                    .width(230.0)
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
            row(ui, "Renderer", |ui| {
                egui::ComboBox::from_id_salt("renderer")
                    .width(330.0)
                    .selected_text(&self.settings.renderer)
                    .show_ui(ui, |ui| {
                        for renderer in &self.renderers {
                            ui.selectable_value(
                                &mut self.settings.renderer,
                                renderer.class.clone(),
                                &renderer.caption,
                            );
                        }
                    });
            });
            row(ui, "", |ui| {
                ui.checkbox(&mut self.settings.detail_textures, "Detail textures");
            });
        });

        panel(ui, "FIXES", |ui| {
            ui.checkbox(
                &mut self.settings.raw_input,
                "Raw mouse input (no acceleration)",
            );
            ui.checkbox(
                &mut self.settings.subtitle_fix,
                "Subtitle fix for wide screens",
            );
            ui.checkbox(&mut self.settings.single_cpu, "Run on a single CPU core");
            ui.checkbox(&mut self.settings.verbose_logging, "Verbose logging");
        });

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

        if ui
            .add(
                egui::Button::new(RichText::new("SAVE SETTINGS").strong().color(BG))
                    .fill(AMBER)
                    .min_size(egui::vec2(180.0, 34.0)),
            )
            .clicked()
        {
            self.save_settings();
        }
    }

    fn mods_ui(&mut self, ui: &mut Ui) {
        panel(ui, "INSTALLED MODS", |ui| {
            ui.label(
                RichText::new("The active mod is passed as -gamename when the game starts.")
                    .color(DIM)
                    .size(12.0),
            );
            ui.add_space(8.0);
            let mut use_mod: Option<String> = None;
            let mut remove_mod: Option<String> = None;
            let mut run_exe: Option<PathBuf> = None;

            mod_card(
                ui,
                "Base game",
                "Original campaign",
                self.settings.active_mod.is_empty(),
                false,
                None,
                || use_mod = Some(String::new()),
                &mut remove_mod,
                &mut run_exe,
            );
            for installed in &self.mods {
                let active = self
                    .settings
                    .active_mod
                    .eq_ignore_ascii_case(&installed.name);
                let name = installed.name.clone();
                let exe = mod_executable(&installed.path);
                mod_card(
                    ui,
                    &installed.name,
                    &installed.path.display().to_string(),
                    active,
                    true,
                    exe.as_deref(),
                    || use_mod = Some(name.clone()),
                    &mut remove_mod,
                    &mut run_exe,
                );
            }

            if let Some(path) = run_exe {
                match std::process::Command::new(&path)
                    .current_dir(path.parent().unwrap_or(&self.game_root))
                    .spawn()
                {
                    Ok(_) => self.notice = Some(format!("Started {}.", path.display())),
                    Err(error) => self.error = Some(format!("Could not start mod: {error}")),
                }
            }
            if let Some(name) = use_mod {
                self.settings.active_mod = name.clone();
                if let Err(error) = persist(&self.paths, &self.settings) {
                    self.error = Some(format!("Could not save active mod: {error}"));
                } else {
                    self.notice = Some(if name.is_empty() {
                        "Base game selected.".into()
                    } else {
                        format!("Active mod: {name}")
                    });
                }
            }
            if let Some(name) = remove_mod {
                self.pending_remove = Some(name);
            }
        });

        panel(ui, "INSTALL FROM ARCHIVE", |ui| {
            ui.label(
                RichText::new("Point this at a ZIP, 7z, RAR or installer you already have.")
                    .color(DIM)
                    .size(12.0),
            );
            row(ui, "Folder name", |ui| {
                ui.text_edit_singleline(&mut self.archive_name);
            });
            row(ui, "Archive path", |ui| {
                ui.text_edit_singleline(&mut self.archive_path);
            });
            if ui.button("INSTALL ARCHIVE").clicked() {
                let game_root = self.game_root.clone();
                let name = self.archive_name.trim().to_owned();
                let archive = PathBuf::from(self.archive_path.trim());
                if name.is_empty() || !archive.is_file() {
                    self.error = Some("Enter a folder name and an existing archive path.".into());
                } else {
                    self.start_job(format!("Installing {name}…"), move |_| {
                        download::install_archive(&game_root, &name, &archive)
                            .map(|path| format!("Installed {name} into {}.", path.display()))
                    });
                }
            }
        });

        if let Some(name) = self.pending_remove.clone() {
            egui::Window::new("Remove mod?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(format!("Delete '{name}' and all its files?"));
                    ui.horizontal(|ui| {
                        if ui.button("DELETE").clicked() {
                            match modkit::remove(&self.game_root, &name) {
                                Ok(_) => {
                                    if self.settings.active_mod.eq_ignore_ascii_case(&name) {
                                        self.settings.active_mod.clear();
                                        let _ = persist(&self.paths, &self.settings);
                                    }
                                    self.refresh_mods();
                                    self.notice = Some(format!("Removed '{name}'."));
                                }
                                Err(error) => self.error = Some(error),
                            }
                            self.pending_remove = None;
                        }
                        if ui.button("CANCEL").clicked() {
                            self.pending_remove = None;
                        }
                    });
                });
        }
    }

    fn data_dirs_ui(&mut self, ui: &mut Ui) {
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

    fn downloads_ui(&mut self, ui: &mut Ui) {
        let mut activate: Option<String> = None;
        panel(ui, "POPULAR MODS", |ui| {
            ui.label(
                RichText::new(
                    "Downloads ModDB mirrors, extracts ZIP/7z/RAR/Inno/NSIS/WIM and installs into the game folder.",
                )
                .color(DIM)
                .size(12.0),
            );
            ui.add_space(6.0);
            let names: Vec<String> = self.mods.iter().map(|m| m.name.clone()).collect();
            egui::ScrollArea::vertical()
                .max_height(520.0)
                .show(ui, |ui| {
                    for category in catalog::Category::ALL {
                        if !catalog::MODS.iter().any(|entry| entry.category == category) {
                            continue;
                        }
                        ui.add_space(14.0);
                        ui.label(
                            RichText::new(category.title())
                                .color(AMBER)
                                .size(10.0)
                                .strong(),
                        );
                        ui.separator();
                        for entry in catalog::MODS
                            .iter()
                            .filter(|entry| entry.category == category)
                        {
                            let installed = catalog::installed_name(entry, &names);
                            ui.add_space(4.0);
                            egui::Frame::new()
                                .fill(PANEL_2)
                                .stroke(Stroke::new(1.0f32, LINE))
                                .inner_margin(egui::Margin::same(12))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(entry.name).strong().size(15.0));
                                            ui.label(
                                                RichText::new(entry.blurb).color(DIM).size(12.0),
                                            );
                                            ui.label(
                                                RichText::new(entry.note)
                                                    .color(DIM)
                                                    .size(9.0)
                                                    .strong(),
                                            );
                                        });
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if let Some(installed) = &installed {
                                                    if self
                                                        .settings
                                                        .active_mod
                                                        .eq_ignore_ascii_case(installed)
                                                    {
                                                        ui.label(
                                                            RichText::new("ACTIVE")
                                                                .color(GREEN)
                                                                .size(10.0),
                                                        );
                                                    } else if ui.button("ACTIVATE").clicked() {
                                                        activate = Some(installed.clone());
                                                    }
                                                } else if entry.automatic {
                                                    if ui.button("INSTALL").clicked() {
                                                        let game_root = self.game_root.clone();
                                                        let folder = catalog::folder_name(entry);
                                                        let name = entry.name.to_owned();
                                                        let page = entry.page;
                                                        let id = entry.download_id;
                                                        self.start_job(
                                                    format!("Installing {name}…"),
                                                    move |tx| {
                                                        // Curated ids are verified stable
                                                        // releases; resolve RSS only when the
                                                        // catalog has no id.
                                                        let file_id = match id {
                                                            Some(id) => id,
                                                            None => download::latest_file_id(page)?,
                                                        };
                                                        let tx = tx.clone();
                                                        download::moddb_install_with_progress(
                                                            &game_root,
                                                            &folder,
                                                            file_id,
                                                            move |read, total| {
                                                                if total > 0 {
                                                                    let _ =
                                                                        tx.send(JobMsg::Progress(
                                                                            read as f32
                                                                                / total as f32,
                                                                        ));
                                                                }
                                                            },
                                                        )
                                                        .map(|path| {
                                                            format!(
                                                                "Installed {name} into {}.",
                                                                path.display()
                                                            )
                                                        })
                                                    },
                                                );
                                                    }
                                                } else {
                                                    ui.label(
                                                        RichText::new("MANUAL")
                                                            .color(DIM)
                                                            .size(10.0),
                                                    );
                                                }
                                                ui.hyperlink_to("MODDB", entry.page);
                                            },
                                        );
                                    });
                                });
                        }
                    }
                });
        });
    }

    fn profile_ui(&mut self, ui: &mut Ui) {
        panel(ui, "PLAYER PROFILE", |ui| {
            let female = self.profile.as_ref().is_some_and(|p| p.female);
            let texture = if female {
                &self.player_female_texture
            } else {
                &self.player_male_texture
            };
            let mut refresh = false;
            let mut open_save_dir = false;

            ui.horizontal_top(|ui| {
                ui.vertical(|ui| match &self.profile {
                    Some(profile) => {
                        ui.label(
                            RichText::new(
                                profile
                                    .character
                                    .clone()
                                    .unwrap_or_else(|| "Unknown character".to_owned()),
                            )
                            .size(24.0)
                            .font(FontId::new(24.0, egui::FontFamily::Name("heading".into())))
                            .color(Color32::WHITE),
                        );
                        if let Some(description) = &profile.description {
                            ui.label(RichText::new(description).size(13.0).color(CYAN));
                        }
                        ui.add_space(12.0);
                        detail_row(
                            ui,
                            "Save",
                            profile
                                .path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("save"),
                        );
                        if let Some(map) = &profile.map_name {
                            detail_row(ui, "Map", map);
                        }
                        detail_row(
                            ui,
                            "Body",
                            profile.mesh.as_deref().unwrap_or(if female {
                                "DeusExCharacters.GFM_Trench"
                            } else {
                                "DeusExCharacters.GM_Trench"
                            }),
                        );
                        detail_row(
                            ui,
                            "Played",
                            &deusexe_core::crashfmt::timestamp(profile.modified),
                        );
                        if profile.stats.is_empty() {
                            detail_row(ui, "Stats", "unchanged from class defaults");
                        } else {
                            egui::Grid::new("profile_stats")
                                .num_columns(2)
                                .spacing([18.0, 8.0])
                                .show(ui, |ui| {
                                    for (key, value) in &profile.stats {
                                        ui.label(RichText::new(key).color(DIM).size(11.0));
                                        ui.label(RichText::new(value).color(TEXT).size(12.0));
                                        ui.end_row();
                                    }
                                });
                        }
                    }
                    None => {
                        ui.label(RichText::new("No save file found").size(22.0).color(DIM));
                        ui.label(
                            RichText::new(
                                self.paths
                                    .data_dir_or_game_root()
                                    .join("Save")
                                    .display()
                                    .to_string(),
                            )
                            .size(10.0)
                            .color(DIM),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Showing the default male JC model.")
                                .color(DIM)
                                .size(10.0),
                        );
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                    egui::Frame::new()
                        .fill(PANEL_2)
                        .stroke(Stroke::new(1.0f32, LINE))
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            ui.add(egui::Image::new((texture.id(), egui::vec2(232.0, 312.0))));
                            ui.label(
                                RichText::new("LATEST SAVE  ·  LIVE MODEL")
                                    .size(8.0)
                                    .color(DIM),
                            );
                        });
                });
            });

            ui.add_space(10.0);
            ui.label(RichText::new("Save file/folder").color(DIM).size(11.0));
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 300.0).max(220.0);
                let path_response = ui.add(
                    egui::TextEdit::singleline(&mut self.save_path_input)
                        .desired_width(width)
                        .font(FontId::new(11.0, egui::FontFamily::Proportional))
                        .hint_text("select a .dxs file or a slot folder"),
                );
                path_response.on_hover_text(&self.save_path_input);
                if ui.button("LOAD SAVE").clicked() {
                    let path = PathBuf::from(self.save_path_input.trim());
                    self.profile = if path.is_dir() {
                        save::latest(&path)
                    } else if path.is_file() {
                        save::from_file(&path)
                    } else {
                        None
                    };
                    if self.profile.is_none() {
                        self.error = Some("Could not read that save file/folder.".into());
                    } else {
                        self.error = None;
                        self.notice = Some("Save loaded.".into());
                    }
                }
                if ui.button("REFRESH").clicked() {
                    refresh = true;
                }
                open_save_dir = ui.button("OPEN FOLDER").clicked();
            });

            if open_save_dir {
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
                let dir = if dir.exists() {
                    dir
                } else {
                    self.paths.data_dir_or_game_root().to_path_buf()
                };
                self.open_folder(&dir);
            }
            if refresh {
                self.profile = load_latest_profile(
                    &self.paths,
                    &self.game_root,
                    (!self.save_dir_setting.is_empty())
                        .then(|| PathBuf::from(&self.save_dir_setting))
                        .as_deref(),
                );
            }
        });
    }

    fn status_ui(&mut self, ui: &mut Ui) {
        if let Some(job) = &self.job {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(&job.label).color(CYAN));
            });
            if let Some(progress) = job.progress {
                ui.add(
                    egui::ProgressBar::new(progress)
                        .desired_width(ui.available_width())
                        .text(format!("{:.0}%", progress * 100.0)),
                );
            }
        }
        if let Some(notice) = &self.notice {
            ui.label(RichText::new(notice).color(GREEN));
        }
        if let Some(error) = &self.error {
            ui.label(RichText::new(error).color(RED));
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        self.logo_time += dt;
        let image = self.logo.render_chrome(self.logo_time * 0.9, 340, 180);
        self.logo_texture.set(image, TextureOptions::LINEAR);
        self.player_time += dt;
        let female = self.profile.as_ref().is_some_and(|p| p.female);
        // JC's default skins live in the game class defaults, so any save
        // identifies a textured pawn; only no save at all is a wireframe.
        let has_skin = self.profile.is_some();
        let angle = std::f32::consts::PI + (self.player_time * 0.5).sin() * 0.45;
        let player_image = if has_skin {
            if female {
                self.player_female.render(angle, 280, 380)
            } else {
                self.player_male.render(angle, 280, 380)
            }
        } else if female {
            self.player_female.render_wireframe(angle, 280, 380)
        } else {
            self.player_male.render_wireframe(angle, 280, 380)
        };
        if female {
            self.player_female_texture
                .set(player_image, TextureOptions::LINEAR);
        } else {
            self.player_male_texture
                .set(player_image, TextureOptions::LINEAR);
        }
        self.poll_job(ctx);

        paint_background(ctx, &self.background);

        egui::SidePanel::left("nav")
            .exact_width(184.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(6, 11, 18, 220))
                    .inner_margin(egui::Margin::symmetric(16, 18)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(icon) = &self.icon {
                        ui.add(egui::Image::new((icon.id(), egui::vec2(42.0, 42.0))));
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("DEUS EXE")
                                .size(18.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.label(RichText::new("R E W R I T T E N").size(7.0).color(DIM));
                    });
                });
                ui.add_space(26.0);
                nav_item(ui, &mut self.tab, Tab::Settings, "SETTINGS", Icon::Sliders);
                nav_item(ui, &mut self.tab, Tab::Profile, "PROFILE", Icon::User);
                nav_item(ui, &mut self.tab, Tab::Mods, "MODS", Icon::Mods);
                nav_item(ui, &mut self.tab, Tab::DataDirs, "DATA DIRS", Icon::Folder);
                nav_item(
                    ui,
                    &mut self.tab,
                    Tab::Downloads,
                    "DOWNLOADER",
                    Icon::Download,
                );
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new("GAME DIRECTORY").size(9.0).color(AMBER));
                    let root = self.game_root.display().to_string();
                    let short = shorten_path(&root, 30);
                    ui.label(RichText::new(short).size(10.0).color(DIM))
                        .on_hover_text(root);
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(22, 16)))
            .show(ctx, |ui| {
                if self.install.is_none() {
                    self.locate_ui(ui);
                    ui.add_space(8.0);
                }
                self.header(ui);
                ui.add_space(10.0);
                self.status_ui(ui);
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Settings => self.settings_ui(ui),
                    Tab::Profile => self.profile_ui(ui),
                    Tab::Mods => self.mods_ui(ui),
                    Tab::DataDirs => self.data_dirs_ui(ui),
                    Tab::Downloads => self.downloads_ui(ui),
                });
                ui.add_space(18.0);
                ui.separator();
                ui.label(
                    RichText::new(
                        "Deus Ex is © Ion Storm / Eidos. 3D logo and backdrop are assets from the game.",
                    )
                    .size(9.0)
                    .color(DIM),
                );
            });

        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 760.0])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(eframe::icon_data::from_png_bytes(ICON).unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native(
        "Deus Exe",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

#[derive(Clone, Copy)]
enum Icon {
    Sliders,
    Mods,
    Folder,
    Download,
    Monitor,
    Shield,
    Volume,
    Save,
    User,
    Gear,
}

fn icon_for(title: &str) -> Icon {
    match title {
        "DISPLAY" => Icon::Monitor,
        "FIXES" => Icon::Shield,
        "AUDIO AND TIMING" => Icon::Volume,
        "INSTALLED MODS" => Icon::Mods,
        "INSTALL FROM ARCHIVE" => Icon::Folder,
        "CUSTOM PATHS" => Icon::Folder,
        "ALWAYS LOADED" => Icon::Save,
        "POPULAR MODS" => Icon::Download,
        "PLAYER PROFILE" => Icon::User,
        _ => Icon::Gear,
    }
}

fn paint_icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    paint_icon_at(ui.painter(), icon, rect, color);
}

fn paint_icon_at(painter: &egui::Painter, icon: Icon, rect: egui::Rect, color: Color32) {
    let stroke = Stroke::new(1.2f32, color);
    let c = rect.center();
    let r = rect.width() * 0.5;
    match icon {
        Icon::Monitor => {
            let body = egui::Rect::from_center_size(
                c - egui::vec2(0.0, r * 0.18),
                egui::vec2(r * 1.7, r * 1.25),
            );
            painter.line_segment([body.left_top(), body.right_top()], stroke);
            painter.line_segment([body.right_top(), body.right_bottom()], stroke);
            painter.line_segment([body.right_bottom(), body.left_bottom()], stroke);
            painter.line_segment([body.left_bottom(), body.left_top()], stroke);
            painter.line_segment(
                [
                    egui::pos2(c.x, body.bottom()),
                    egui::pos2(c.x, rect.bottom()),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - r * 0.5, rect.bottom()),
                    egui::pos2(c.x + r * 0.5, rect.bottom()),
                ],
                stroke,
            );
        }
        Icon::Sliders => {
            for (offset, knob) in [(0.28f32, 0.35f32), (0.55, 0.65), (0.8, 0.42)] {
                let y = rect.top() + rect.height() * offset;
                painter.line_segment(
                    [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                    stroke,
                );
                let x = rect.left() + rect.width() * knob;
                painter.circle_filled(egui::pos2(x, y), 1.8, color);
            }
        }
        Icon::Mods => {
            for (x, y) in [(0.12, 0.12), (0.56, 0.12), (0.12, 0.56), (0.56, 0.56)] {
                let square = egui::Rect::from_min_size(
                    egui::pos2(
                        rect.left() + rect.width() * x,
                        rect.top() + rect.height() * y,
                    ),
                    egui::vec2(rect.width() * 0.3, rect.height() * 0.3),
                );
                painter.rect_filled(square, 0.0, color);
            }
        }
        Icon::Folder => {
            let points = vec![
                egui::pos2(rect.left(), rect.bottom()),
                egui::pos2(rect.left(), rect.top() + r * 0.5),
                egui::pos2(c.x - r * 0.2, rect.top() + r * 0.5),
                egui::pos2(c.x, rect.top()),
                egui::pos2(rect.right(), rect.top()),
                egui::pos2(rect.right(), rect.bottom()),
            ];
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        Icon::Download => {
            let top = rect.top();
            let bottom = rect.bottom();
            painter.line_segment(
                [egui::pos2(c.x, top), egui::pos2(c.x, bottom - r * 0.5)],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - r * 0.45, bottom - r * 0.9),
                    egui::pos2(c.x, bottom - r * 0.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x + r * 0.45, bottom - r * 0.9),
                    egui::pos2(c.x, bottom - r * 0.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left(), bottom),
                    egui::pos2(rect.right(), bottom),
                ],
                stroke,
            );
        }
        Icon::Shield => {
            let points = vec![
                egui::pos2(c.x, rect.top()),
                egui::pos2(rect.right(), rect.top() + r * 0.45),
                egui::pos2(c.x + r * 0.55, rect.bottom()),
                egui::pos2(c.x, rect.bottom() - r * 0.2),
                egui::pos2(c.x - r * 0.55, rect.bottom()),
                egui::pos2(rect.left(), rect.top() + r * 0.45),
            ];
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        Icon::Volume => {
            painter.line_segment(
                [
                    egui::pos2(rect.left(), c.y - r * 0.3),
                    egui::pos2(rect.left() + r * 0.5, c.y - r * 0.3),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left(), c.y + r * 0.3),
                    egui::pos2(rect.left() + r * 0.5, c.y + r * 0.3),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left() + r * 0.5, c.y - r * 0.6),
                    egui::pos2(c.x + r * 0.2, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left() + r * 0.5, c.y + r * 0.6),
                    egui::pos2(c.x + r * 0.2, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left() + r * 0.5, c.y - r * 0.6),
                    egui::pos2(rect.left() + r * 0.5, c.y + r * 0.6),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x + r * 0.5, c.y - r * 0.45),
                    egui::pos2(rect.right(), c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x + r * 0.5, c.y + r * 0.45),
                    egui::pos2(rect.right(), c.y),
                ],
                stroke,
            );
        }
        Icon::Save => {
            painter.line_segment([rect.left_top(), rect.left_bottom()], stroke);
            painter.line_segment([rect.left_bottom(), rect.right_bottom()], stroke);
            painter.line_segment([rect.right_bottom(), rect.right_top()], stroke);
            painter.line_segment([rect.right_top(), rect.left_top()], stroke);
            painter.line_segment(
                [
                    egui::pos2(rect.left() + r * 0.4, rect.top() + r * 0.4),
                    egui::pos2(rect.right() - r * 0.4, rect.top() + r * 0.4),
                ],
                stroke,
            );
        }
        Icon::User => {
            painter.circle_stroke(egui::pos2(c.x, rect.top() + r * 0.45), r * 0.32, stroke);
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(rect.left() + r * 0.15, rect.bottom()),
                    egui::pos2(rect.left() + r * 0.3, c.y + r * 0.15),
                    egui::pos2(rect.right() - r * 0.3, c.y + r * 0.15),
                    egui::pos2(rect.right() - r * 0.15, rect.bottom()),
                ],
                stroke,
            ));
        }
        Icon::Gear => {
            painter.circle_stroke(c, r * 0.45, stroke);
            for angle in [0.0f32, 1.57, 3.14, 4.71] {
                let dir = egui::vec2(angle.cos(), angle.sin());
                painter.line_segment([c + dir * r * 0.45, c + dir * r * 0.95], stroke);
            }
        }
    }
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "rajdhani".to_owned(),
        egui::FontData::from_static(RAJDHANI).into(),
    );
    fonts.font_data.insert(
        "chakra".to_owned(),
        egui::FontData::from_static(CHAKRA).into(),
    );
    fonts.font_data.insert(
        "orbitron".to_owned(),
        egui::FontData::from_static(ORBITRON).into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "rajdhani".to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(1, "chakra".to_owned());
    fonts.families.insert(
        egui::FontFamily::Name("heading".into()),
        vec!["orbitron".to_owned(), "chakra".to_owned()],
    );
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "chakra".to_owned());
    ctx.set_fonts(fonts);
}

fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();
    let input = Color32::from_rgb(7, 14, 21);
    let hairline = Color32::from_rgb(34, 56, 72);
    visuals.dark_mode = true;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = PANEL;
    visuals.window_stroke = Stroke::new(1.0f32, hairline);
    visuals.extreme_bg_color = input;
    visuals.faint_bg_color = Color32::from_rgb(12, 22, 32);
    visuals.code_bg_color = input;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(111, 183, 212, 46);
    visuals.selection.stroke = Stroke::new(1.0f32, CYAN);
    visuals.hyperlink_color = CYAN;
    visuals.override_text_color = Some(TEXT);
    visuals.window_corner_radius = egui::CornerRadius::same(2);
    visuals.menu_corner_radius = egui::CornerRadius::same(2);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0f32, hairline);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0f32, TEXT);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(2);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(30, 52, 66);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(14, 26, 36);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0f32, hairline);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0f32, TEXT);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(2);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(24, 44, 58);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(24, 44, 58);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0f32, CYAN);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(2);
    visuals.widgets.active.bg_fill = Color32::from_rgb(32, 58, 74);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(32, 58, 74);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0f32, AMBER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(2);
    visuals.widgets.open.bg_fill = PANEL_2;
    visuals.widgets.open.weak_bg_fill = PANEL_2;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0f32, hairline);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0f32, TEXT);
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(2);
    style.visuals = visuals;
    ctx.set_theme(egui::Theme::Dark);
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    style.spacing.interact_size = egui::vec2(40.0, 30.0);
    style.spacing.scroll.floating = false;
    style.spacing.scroll.foreground_color = false;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.bar_inner_margin = 3.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(28.0, egui::FontFamily::Name("heading".into())),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(14.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::new(13.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        FontId::new(11.0, egui::FontFamily::Proportional),
    );
    ctx.set_style(style);
}
fn shorten_path(path: &str, max: usize) -> String {
    if path.chars().count() <= max {
        return path.to_owned();
    }
    let tail: String = path
        .chars()
        .rev()
        .take(max.saturating_sub(3))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("...{tail}")
}

fn paint_background(ctx: &egui::Context, background: &TextureHandle) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.image(
        background.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::from_white_alpha(96),
    );
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(3, 7, 12, 196));
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0f32, Color32::from_rgba_unmultiplied(150, 220, 255, 4)),
        );
        y += 4.0;
    }
}

fn panel(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_space(10.0);
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0f32, LINE))
        .corner_radius(egui::CornerRadius::same(2))
        .inner_margin(egui::Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                paint_icon(ui, icon_for(title), 13.0, CYAN);
                ui.label(
                    RichText::new(title)
                        .size(10.0)
                        .strong()
                        .color(Color32::from_rgb(159, 182, 198)),
                );
            });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(12.0);
            add(ui);
        });
}

fn detail_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(64.0, 20.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.label(RichText::new(label).color(DIM).size(10.0));
            },
        );
        ui.add_space(10.0);
        ui.label(RichText::new(value).color(TEXT).size(12.0));
    });
}

fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.allocate_ui_with_layout(
            egui::vec2(150.0, 22.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.label(RichText::new(label).color(DIM).size(12.0));
            },
        );
        ui.add_space(10.0);
        add(ui);
    });
    ui.add_space(3.0);
}

fn nav_item(ui: &mut Ui, tab: &mut Tab, value: Tab, label: &str, icon: Icon) {
    let selected = *tab == value;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 38.0), egui::Sense::click());
    let color = if selected {
        Color32::WHITE
    } else if response.hovered() {
        TEXT
    } else {
        DIM
    };
    if selected {
        ui.painter()
            .rect_filled(rect, 2.0, Color32::from_rgb(16, 33, 45));
        ui.painter().line_segment(
            [rect.left_top(), rect.left_bottom()],
            Stroke::new(2.0f32, AMBER),
        );
    } else if response.hovered() {
        ui.painter().rect_filled(
            rect,
            2.0,
            Color32::from_rgba_unmultiplied(111, 183, 212, 12),
        );
    }
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 18.0, rect.center().y),
        egui::vec2(15.0, 15.0),
    );
    paint_icon_at(ui.painter(), icon, icon_rect, color);
    ui.painter().text(
        egui::pos2(rect.left() + 36.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::new(12.0, egui::FontFamily::Proportional),
        color,
    );
    if response.clicked() {
        *tab = value;
    }
}

fn mod_card(
    ui: &mut Ui,
    name: &str,
    detail: &str,
    active: bool,
    removable: bool,
    exe: Option<&Path>,
    mut use_mod: impl FnMut(),
    remove_clicked: &mut Option<String>,
    run_exe: &mut Option<PathBuf>,
) {
    egui::Frame::new()
        .fill(PANEL_2)
        .stroke(Stroke::new(1.0f32, LINE))
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).strong().size(15.0));
                    ui.label(RichText::new(detail).color(DIM).size(10.0));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if active {
                        ui.label(RichText::new("ACTIVE").color(GREEN).size(10.0));
                    } else if ui.button("USE").clicked() {
                        use_mod();
                    }
                    if let Some(exe) = exe {
                        if ui.button("RUN EXE").clicked() {
                            *run_exe = Some(exe.to_path_buf());
                        }
                    }
                    if removable
                        && ui
                            .add(egui::Button::new(RichText::new("REMOVE").color(RED)))
                            .clicked()
                    {
                        *remove_clicked = Some(name.to_owned());
                    }
                });
            });
        });
    ui.add_space(6.0);
}

fn mod_executable(dir: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                && !path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                    let n = n.to_ascii_lowercase();
                    n.contains("unins") || n.contains("setup") || n.contains("install")
                })
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

fn load_latest_profile(
    paths: &GamePaths,
    game_root: &Path,
    override_dir: Option<&Path>,
) -> Option<save::SaveProfile> {
    // An explicitly chosen folder is authoritative; only fall back to
    // discovery when it contains no readable save.
    if let Some(dir) = override_dir {
        if let Some(profile) = save::latest(dir) {
            return Some(profile);
        }
    }
    if let Some(dir) = std::env::var_os("DEUSEXE_SAVE_DIR") {
        if let Some(profile) = save::latest(Path::new(&dir)) {
            return Some(profile);
        }
    }
    let mut candidates = Vec::new();
    candidates.push(paths.data_dir_or_game_root().join("Save"));
    candidates.push(game_root.join("Save"));
    if let Some(documents) = dirs::document_dir() {
        candidates.push(documents.join("Deus Ex").join("Save"));
        candidates.push(documents.join("My Games").join("Deus Ex").join("Save"));
    }
    // Steam Cloud copies live under userdata/<id>/<appid>/remote.
    for root in platform::steam_roots() {
        if let Ok(users) = std::fs::read_dir(root.join("userdata")) {
            for user in users.flatten() {
                candidates.push(user.path().join("6910").join("remote").join("Save"));
            }
        }
    }
    candidates.sort();
    candidates.dedup();
    candidates
        .iter()
        .filter_map(|dir| save::latest(dir))
        .max_by_key(|profile| profile.modified)
}

fn load_saved_game_dir(path: &Path) -> Option<PathBuf> {
    let ini = read_ini(path)?;
    let value = ini.get("Launcher", "GameDir")?;
    (!value.trim().is_empty()).then(|| PathBuf::from(value.trim()))
}

fn save_launcher_dir(path: &Path, game_root: &Path) -> std::io::Result<()> {
    let mut ini = read_ini(path).unwrap_or_default();
    ini.set("Launcher", "GameDir", &game_root.display().to_string());
    write_ini(path, &ini)
}

fn launcher_value(path: &Path, key: &str) -> Option<String> {
    let ini = read_ini(path)?;
    ini.get("Launcher", key)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

fn save_launcher_settings(
    path: &Path,
    game_root: &Path,
    save_dir: &str,
    config_file: &str,
) -> std::io::Result<()> {
    let mut ini = read_ini(path).unwrap_or_default();
    ini.set("Launcher", "GameDir", &game_root.display().to_string());
    ini.set("Launcher", "SaveDir", save_dir.trim());
    ini.set("Launcher", "ConfigFile", config_file.trim());
    write_ini(path, &ini)
}

fn open_file(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let result = std::process::Command::new("cmd")
        .args(["/C", "start", "", &path.display().to_string()])
        .spawn();
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = std::process::Command::new("xdg-open").arg(path).spawn();
    result
        .map(|_| ())
        .map_err(|error| format!("Could not open {}: {error}", path.display()))
}

fn load_settings(paths: &GamePaths) -> Settings {
    let system = read_ini(&paths.system_ini).unwrap_or_default();
    let user = read_ini(&paths.user_ini).unwrap_or_default();
    Settings::load(&system, &user)
}

fn load_data_dirs(paths: &GamePaths, game_root: &Path) -> (Vec<DirRow>, Vec<String>) {
    let system = read_ini(&paths.system_ini).unwrap_or_default();
    let defaults = read_ini(&paths.system_dir.join("Default.ini"))
        .map(|ini| datadirs::default_paths(&ini))
        .unwrap_or_default();
    let current = datadirs::current_paths(&system);
    let ints = datadirs::current_int_paths(&system);
    let all: Vec<&String> = current.iter().chain(ints.iter()).collect();

    let mut rows: Vec<DirRow> = datadirs::scan(game_root)
        .into_iter()
        .map(|candidate| DirRow {
            checked: candidate
                .entries
                .iter()
                .any(|entry| all.iter().any(|value| value.eq_ignore_ascii_case(entry))),
            dir: candidate.dir,
            entries: candidate.entries,
        })
        .collect();
    for entry in all {
        if defaults.iter().any(|d| d.eq_ignore_ascii_case(entry)) {
            continue;
        }
        if rows
            .iter()
            .any(|row| row.entries.iter().any(|e| e.eq_ignore_ascii_case(entry)))
        {
            continue;
        }
        rows.push(DirRow {
            dir: entry.clone(),
            entries: vec![entry.clone()],
            checked: true,
        });
    }
    (rows, defaults)
}

fn read_ini(path: &Path) -> Option<Ini> {
    std::fs::read(path).ok().map(|b| Ini::parse_bytes(&b))
}

fn write_ini(path: &Path, ini: &Ini) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, ini.to_bytes())
}

fn persist(paths: &GamePaths, settings: &Settings) -> std::io::Result<()> {
    let mut system = read_ini(&paths.system_ini).unwrap_or_default();
    let mut user = read_ini(&paths.user_ini).unwrap_or_default();
    settings.save(&mut system, &mut user);
    write_ini(&paths.system_ini, &system)?;
    write_ini(&paths.user_ini, &user)?;
    let dxvk_path = paths.system_dir.join("dxvk.conf");
    if dxvk_path.exists() {
        let content = std::fs::read(&dxvk_path)?;
        let text = String::from_utf8_lossy(&content);
        let updated = dxvk::update(&text, settings.fps_limit as i64);
        if updated != text {
            std::fs::write(&dxvk_path, updated)?;
        }
    }
    Ok(())
}

fn display_resolutions() -> Vec<(u32, u32)> {
    #[cfg(windows)]
    {
        deusexe_win::resolutions()
    }
    #[cfg(not(windows))]
    {
        deusexe_core::display::fallback_resolutions()
    }
}

fn decode_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> TextureHandle {
    decode_texture_opt(ctx, name, bytes).expect("embedded image")
}

fn decode_texture_opt(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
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

fn sys(paths: &GamePaths) -> PathBuf {
    paths.system_dir.clone()
}

/// Mods such as TNM and Revision ship their own `Launch.exe`; it sets up
/// state that a bare `-gamename` launch does not.
fn mod_launcher(game_root: &Path, active_mod: &str) -> Option<PathBuf> {
    if active_mod.is_empty() {
        return None;
    }
    let launch = game_root.join(active_mod).join("Launch.exe");
    launch.is_file().then_some(launch)
}

#[cfg(test)]
mod launcher_tests {
    use super::*;

    #[test]
    fn finds_a_mod_launcher_only_when_two_components_exist() {
        let dir = std::env::temp_dir().join(format!("deusexe-launch-test-{}", std::process::id()));
        let mod_dir = dir.join("TNM");
        std::fs::create_dir_all(&mod_dir).unwrap();
        assert_eq!(mod_launcher(&dir, ""), None);
        assert_eq!(mod_launcher(&dir, "TNM"), None);
        std::fs::write(mod_dir.join("Launch.exe"), b"").unwrap();
        assert_eq!(mod_launcher(&dir, "TNM"), Some(mod_dir.join("Launch.exe")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
