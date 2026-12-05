#![cfg_attr(windows, windows_subsystem = "windows")]

mod model;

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

const BG: Color32 = Color32::from_rgb(5, 8, 13);
const PANEL: Color32 = Color32::from_rgb(10, 18, 27);
const PANEL_2: Color32 = Color32::from_rgb(14, 25, 37);
const LINE: Color32 = Color32::from_rgb(38, 68, 92);
const TEXT: Color32 = Color32::from_rgb(199, 214, 226);
const DIM: Color32 = Color32::from_rgb(124, 147, 166);
const CYAN: Color32 = Color32::from_rgb(88, 200, 232);
const AMBER: Color32 = Color32::from_rgb(232, 180, 90);
const GREEN: Color32 = Color32::from_rgb(121, 214, 154);
const RED: Color32 = Color32::from_rgb(224, 108, 108);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Settings,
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

struct Job {
    rx: Receiver<Result<String, String>>,
    label: String,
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
    logo: Mesh,
    logo_texture: TextureHandle,
    logo_time: f32,
    background: TextureHandle,
    icon: Option<TextureHandle>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut options = Options::parse(std::env::args().skip(1));
        options.apply_environment(
            std::env::var_os(ENV_LOCAL_DATA),
            std::env::var_os(ENV_GAME_NAME),
        );

        let (system_dir, documents, install) = match std::env::var_os("DEUSEXE_SYSTEM_DIR") {
            Some(dir) => (PathBuf::from(dir), dirs::document_dir(), None),
            None => match platform::discover(None) {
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

        apply_theme(&cc.egui_ctx);
        let tab = match std::env::var("DEUSEXE_TAB").as_deref() {
            Ok("mods") => Tab::Mods,
            Ok("data") | Ok("datadirs") => Tab::DataDirs,
            Ok("downloads") => Tab::Downloads,
            _ => Tab::Settings,
        };
        let logo = Mesh::from_json(LOGO_JSON);
        let logo_texture =
            cc.egui_ctx
                .load_texture("dxlogo", logo.render(0.0, 460, 230), TextureOptions::LINEAR);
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
            logo,
            logo_texture,
            logo_time: 0.0,
            background,
            icon,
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
        work: impl FnOnce() -> Result<String, String> + Send + 'static,
    ) {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(work());
        });
        self.job = Some(Job {
            rx,
            label: label.into(),
        });
    }

    fn poll_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else {
            return;
        };
        match job.rx.try_recv() {
            Ok(Ok(message)) => {
                self.notice = Some(message);
                self.error = None;
                self.job = None;
                self.refresh_mods();
            }
            Ok(Err(error)) => {
                self.error = Some(error);
                self.notice = None;
                self.job = None;
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
            Err(TryRecvError::Disconnected) => {
                self.error = Some("Installer stopped unexpectedly.".into());
                self.job = None;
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
            let mut command = std::process::Command::new(&install.executable);
            command.current_dir(&install.system_dir);
            if !self.settings.active_mod.is_empty() {
                command.arg("-gamename").arg(&self.settings.active_mod);
            }
            match command.spawn() {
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
                        Tab::Mods => "Mods",
                        Tab::DataDirs => "Data directories",
                        Tab::Downloads => "Downloader",
                    })
                    .size(34.0)
                    .strong()
                    .color(Color32::from_rgb(237, 246, 251)),
                );
                ui.label(
                    RichText::new(match self.tab {
                        Tab::Settings => "Every option from the original Deus Exe, native.",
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
                let size = egui::vec2(430.0, 230.0);
                ui.add(egui::Image::new((self.logo_texture.id(), size)));
            });
        });
    }

    fn settings_ui(&mut self, ui: &mut Ui) {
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
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("CONFIG").color(AMBER).size(10.0));
            ui.label(
                RichText::new(self.paths.system_ini.display().to_string())
                    .color(DIM)
                    .size(11.0),
            );
            if ui.button("OPEN SAVE FOLDER").clicked() {
                let dir = self.paths.data_dir_or_game_root().to_path_buf();
                self.open_folder(&dir);
            }
        });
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

            egui::Grid::new("mods")
                .num_columns(3)
                .striped(false)
                .show(ui, |ui| {
                    mod_row(
                        ui,
                        "Base game",
                        "Original campaign",
                        self.settings.active_mod.is_empty(),
                        || {
                            use_mod = Some(String::new());
                        },
                        None,
                        &mut remove_mod,
                    );
                    for installed in &self.mods {
                        let active = self
                            .settings
                            .active_mod
                            .eq_ignore_ascii_case(&installed.name);
                        let name = installed.name.clone();
                        mod_row(
                            ui,
                            &installed.name,
                            &installed.path.display().to_string(),
                            active,
                            || use_mod = Some(name.clone()),
                            Some(&installed.name),
                            &mut remove_mod,
                        );
                    }
                });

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
                    self.start_job(format!("Installing {name}…"), move || {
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
                    for entry in catalog::MODS {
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
                                        ui.label(RichText::new(entry.blurb).color(DIM).size(12.0));
                                        ui.label(
                                            RichText::new(entry.note).color(DIM).size(9.0).strong(),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if installed.is_some() {
                                            ui.label(
                                                RichText::new("INSTALLED").color(GREEN).size(10.0),
                                            );
                                        } else if entry.automatic {
                                            if ui.button("INSTALL").clicked() {
                                                let game_root = self.game_root.clone();
                                                let folder = catalog::folder_name(entry);
                                                let name = entry.name.to_owned();
                                                let id = entry.download_id.unwrap_or_default();
                                                self.start_job(
                                                    format!("Installing {name}…"),
                                                    move || {
                                                        download::moddb_install(
                                                            &game_root, &folder, id,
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
                                            ui.label(RichText::new("MANUAL").color(DIM).size(10.0));
                                        }
                                        ui.hyperlink_to("MODDB", entry.page);
                                    });
                                });
                            });
                    }
                });
        });
    }

    fn status_ui(&mut self, ui: &mut Ui) {
        if let Some(job) = &self.job {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(&job.label).color(CYAN));
            });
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
        let image = self.logo.render(self.logo_time * 0.6, 460, 230);
        self.logo_texture.set(image, TextureOptions::LINEAR);
        self.poll_job(ctx);

        paint_background(ctx, &self.background);

        egui::SidePanel::left("nav")
            .exact_width(196.0)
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
                nav_item(ui, &mut self.tab, Tab::Settings, "SETTINGS");
                nav_item(ui, &mut self.tab, Tab::Mods, "MODS");
                nav_item(ui, &mut self.tab, Tab::DataDirs, "DATA DIRS");
                nav_item(ui, &mut self.tab, Tab::Downloads, "DOWNLOADER");
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new("GAME DIRECTORY").size(8.0).color(AMBER));
                    ui.label(
                        RichText::new(self.game_root.display().to_string())
                            .size(9.0)
                            .color(DIM),
                    );
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(28, 22)))
            .show(ctx, |ui| {
                self.header(ui);
                ui.add_space(10.0);
                self.status_ui(ui);
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Settings => self.settings_ui(ui),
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
            .with_inner_size([1180.0, 820.0])
            .with_min_inner_size([900.0, 600.0])
            .with_icon(eframe::icon_data::from_png_bytes(ICON).unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native(
        "Deus Exe",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(4, 9, 14);
    visuals.faint_bg_color = Color32::from_rgb(12, 22, 32);
    visuals.selection.bg_fill = Color32::from_rgb(40, 90, 115);
    visuals.selection.stroke = Stroke::new(1.0f32, CYAN);
    visuals.override_text_color = Some(TEXT);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(16, 28, 40);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(16, 28, 40);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0f32, LINE);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(30, 56, 76);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0f32, CYAN);
    visuals.widgets.active.bg_fill = Color32::from_rgb(40, 78, 102);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0f32, CYAN);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0f32, TEXT);
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(30.0, egui::FontFamily::Proportional),
    );
    ctx.set_style(style);
}

fn paint_background(ctx: &egui::Context, background: &TextureHandle) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.image(
        background.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::from_white_alpha(120),
    );
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(3, 7, 12, 185));
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0f32, Color32::from_rgba_unmultiplied(150, 220, 255, 8)),
        );
        y += 4.0;
    }
}

fn panel(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_space(6.0);
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0f32, LINE))
        .inner_margin(egui::Margin::symmetric(18, 16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(title).size(10.0).strong().color(CYAN));
            ui.add_space(8.0);
            add(ui);
        });
}

fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [180.0, 22.0],
            egui::Label::new(RichText::new(label).color(DIM).size(12.0)),
        );
        add(ui);
    });
}

fn nav_item(ui: &mut Ui, tab: &mut Tab, value: Tab, label: &str) {
    let selected = *tab == value;
    let text = RichText::new(label)
        .size(10.0)
        .strong()
        .color(if selected { CYAN } else { DIM });
    let response = ui.add_sized(
        [164.0, 30.0],
        egui::Button::new(text)
            .fill(if selected {
                Color32::from_rgba_unmultiplied(88, 200, 232, 26)
            } else {
                Color32::TRANSPARENT
            })
            .stroke(Stroke::NONE),
    );
    if response.clicked() {
        *tab = value;
    }
}

fn mod_row(
    ui: &mut Ui,
    name: &str,
    detail: &str,
    active: bool,
    mut use_mod: impl FnMut(),
    remove: Option<&str>,
    remove_clicked: &mut Option<String>,
) {
    ui.vertical(|ui| {
        ui.label(RichText::new(name).strong().size(14.0));
        ui.label(RichText::new(detail).color(DIM).size(10.0));
    });
    if active {
        ui.label(RichText::new("ACTIVE").color(GREEN).size(10.0));
    } else if ui.button("USE").clicked() {
        use_mod();
    }
    if let Some(name) = remove {
        if ui
            .add(egui::Button::new(RichText::new("REMOVE").color(RED)))
            .clicked()
        {
            *remove_clicked = Some(name.to_owned());
        }
    } else {
        ui.label("");
    }
    ui.end_row();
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
