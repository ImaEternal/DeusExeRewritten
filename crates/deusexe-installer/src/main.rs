#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use deusexe_platform::{self as platform, Install};
use eframe::egui::{self, Color32, FontId, RichText, Stroke};

include!(concat!(env!("OUT_DIR"), "/payload.rs"));

const DISCORD_URL: &str = "https://discord.gg/FD2H3ZfZaJ";
const WINDOW_SIZE: [f32; 2] = [560.0, 340.0];

const ICON: &[u8] = include_bytes!("../../deusexe-launcher/assets/icon.png");
const CHAKRA: &[u8] = include_bytes!("../../deusexe-launcher/assets/fonts/ChakraPetch-Medium.ttf");
const ORBITRON: &[u8] = include_bytes!("../../deusexe-launcher/assets/fonts/Orbitron[wght].ttf");

const BG: Color32 = Color32::from_rgb(3, 7, 14);
const PANEL: Color32 = Color32::from_rgb(7, 13, 24);
const PANEL_2: Color32 = Color32::from_rgb(10, 19, 34);
const LINE: Color32 = Color32::from_rgb(24, 50, 86);
const LINE_HI: Color32 = Color32::from_rgb(46, 100, 170);
const TEXT: Color32 = Color32::from_rgb(190, 210, 232);
const DIM: Color32 = Color32::from_rgb(104, 128, 160);
const PHOS: Color32 = Color32::from_rgb(92, 170, 255);
const CYAN: Color32 = Color32::from_rgb(140, 218, 255);
const AMBER: Color32 = Color32::from_rgb(255, 176, 60);
const RED: Color32 = Color32::from_rgb(255, 86, 110);

enum Status {
    DetectFailed,
    Installing(f32, String),
    Done(PathBuf),
    Error(String),
}

enum Msg {
    Progress(f32, String),
    Done(PathBuf),
    Err(String),
}

struct InstallerApp {
    path_input: String,
    status: Status,
    rx: Option<Receiver<Msg>>,
}

impl InstallerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_theme(&cc.egui_ctx);
        let install = platform::discover(None);
        let path_input = install
            .as_ref()
            .map(|i| i.game_root.display().to_string())
            .unwrap_or_default();
        let mut app = Self {
            path_input,
            status: Status::DetectFailed,
            rx: None,
        };
        if let Some(install) = install {
            app.start_install(install);
        }
        app
    }

    fn start_install(&mut self, install: Install) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.status = Status::Installing(0.15, "Preparing DeusEx.exe...".into());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Progress(0.35, "Backing up original DeusEx.exe...".into()));
            if let Err(e) = install_payload(&install.executable, PAYLOAD) {
                let _ = tx.send(Msg::Err(e));
                return;
            }
            let _ = tx.send(Msg::Progress(0.85, "Opening Discord community...".into()));
            open_url(DISCORD_URL);
            let _ = tx.send(Msg::Done(install.executable));
        });
    }

    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::Progress(p, label) => self.status = Status::Installing(p, label),
                Msg::Done(exe) => {
                    self.status = Status::Done(exe);
                    self.rx = None;
                    break;
                }
                Msg::Err(e) => {
                    self.status = Status::Error(e);
                    self.rx = None;
                    break;
                }
            }
        }
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        if self.rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(20.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("DEUS EXE")
                            .font(FontId::new(20.0, egui::FontFamily::Name("heading".into())))
                            .color(CYAN),
                    );
                    ui.label(
                        RichText::new("INSTALLER")
                            .font(FontId::new(14.0, egui::FontFamily::Monospace))
                            .color(DIM),
                    );
                });
                ui.add_space(10.0);

                egui::Frame::new()
                    .fill(PANEL)
                    .stroke(Stroke::new(1.0_f32, LINE_HI))
                    .inner_margin(16.0)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new("GAME DIRECTORY").color(DIM).size(11.0));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let busy = self.rx.is_some();
                            ui.add_enabled(
                                !busy,
                                egui::TextEdit::singleline(&mut self.path_input)
                                    .desired_width(360.0),
                            );
                            if ui.add_enabled(!busy, egui::Button::new("Browse")).clicked()
                                && let Some(dir) = rfd::FileDialog::new().pick_folder()
                            {
                                self.path_input = dir.display().to_string();
                                if let Some(install) = Install::open(&dir) {
                                    self.start_install(install);
                                } else {
                                    self.status = Status::Error(format!(
                                        "No System\\DeusEx.exe found in '{}'.",
                                        dir.display()
                                    ));
                                }
                            }
                        });

                        ui.add_space(16.0);
                        match &self.status {
                            Status::DetectFailed => {
                                ui.label(
                                    RichText::new(
                                        "Deus Ex install not auto-detected. Browse to your game folder.",
                                    )
                                    .color(AMBER),
                                );
                            }
                            Status::Installing(pct, msg) => {
                                ui.label(RichText::new(msg).color(TEXT));
                                ui.add_space(6.0);
                                ui.add(egui::ProgressBar::new(*pct).fill(PHOS));
                            }
                            Status::Done(exe) => {
                                ui.label(
                                    RichText::new(format!("Installed {}", exe.display())).color(CYAN),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(format!("Opened Discord: {DISCORD_URL}"))
                                        .color(DIM),
                                );
                                ui.add_space(14.0);
                                ui.horizontal(|ui| {
                                    let launch = egui::Button::new(
                                        RichText::new("LAUNCH DEUS EXE").color(BG).strong(),
                                    )
                                    .fill(AMBER);
                                    if ui.add(launch).clicked() {
                                        if let Some(dir) = exe.parent() {
                                            let _ = std::process::Command::new(exe)
                                                .current_dir(dir)
                                                .spawn();
                                        }
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                    if ui.button("Close").clicked() {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                });
                            }
                            Status::Error(err) => {
                                ui.label(RichText::new(err).color(RED));
                                ui.add_space(10.0);
                                if ui.button("Retry").clicked() {
                                    let p = PathBuf::from(self.path_input.trim());
                                    if let Some(install) = Install::open(&p) {
                                        self.start_install(install);
                                    }
                                }
                            }
                        }
                    });
            });
    }
}

/// Backs up stock `DeusEx.exe` once (`DeusEx.exe.stock.bak`) and writes `payload`.
fn install_payload(target_exe: &Path, payload: &[u8]) -> Result<(), String> {
    if payload.is_empty() {
        return Err("Installer payload is empty (build deusexe-game first).".into());
    }
    let backup = target_exe.with_file_name("DeusEx.exe.stock.bak");
    if target_exe.is_file() && !backup.exists() {
        let len = std::fs::metadata(target_exe).map(|m| m.len()).unwrap_or(0);
        // Stock DeusEx.exe is ~64 KB; avoid overwriting backup if already replaced.
        if len < 512 * 1024 {
            std::fs::copy(target_exe, &backup)
                .map_err(|e| format!("Could not back up stock DeusEx.exe: {e}"))?;
        }
    }
    std::fs::write(target_exe, payload)
        .map_err(|e| format!("Could not write {}: {e} (close DeusEx.exe first)", target_exe.display()))
}

fn open_url(url: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

fn install_theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("chakra".into(), egui::FontData::from_static(CHAKRA).into());
    fonts.font_data.insert("orbitron".into(), egui::FontData::from_static(ORBITRON).into());
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "chakra".into());
    fonts.families.insert(
        egui::FontFamily::Name("heading".into()),
        vec!["orbitron".into(), "chakra".into()],
    );
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();
    let sharp = egui::CornerRadius::ZERO;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = PANEL;
    visuals.window_stroke = Stroke::new(1.0_f32, LINE_HI);
    visuals.extreme_bg_color = Color32::from_rgb(4, 9, 16);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.noninteractive.corner_radius = sharp;
    visuals.widgets.inactive.bg_fill = PANEL_2;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.inactive.corner_radius = sharp;
    visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(92, 170, 255, 25);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, PHOS);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, CYAN);
    visuals.widgets.hovered.corner_radius = sharp;
    visuals.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(92, 170, 255, 45);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, CYAN);
    visuals.widgets.active.corner_radius = sharp;
    style.visuals = visuals;
    ctx.set_style(style);
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(WINDOW_SIZE)
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(eframe::icon_data::from_png_bytes(ICON).unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native(
        "Deus Exe Installer",
        options,
        Box::new(|cc| Ok(Box::new(InstallerApp::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::install_payload;

    #[test]
    fn install_replaces_exe_and_creates_backup_once() {
        let dir = std::env::temp_dir().join(format!("deusexe-inst-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("DeusEx.exe");
        std::fs::write(&exe, b"stock-64k").unwrap();

        install_payload(&exe, b"new-unified-exe").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new-unified-exe");
        assert_eq!(
            std::fs::read(dir.join("DeusEx.exe.stock.bak")).unwrap(),
            b"stock-64k"
        );

        install_payload(&exe, b"newer-exe").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"newer-exe");
        assert_eq!(
            std::fs::read(dir.join("DeusEx.exe.stock.bak")).unwrap(),
            b"stock-64k"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
