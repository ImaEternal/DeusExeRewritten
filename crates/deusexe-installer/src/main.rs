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
    Ready,
    NotFound,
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
        install_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx);
        let install = platform::discover(None);
        let (path_input, status) = match install {
            Some(i) => (i.game_root.display().to_string(), Status::Ready),
            None => (String::new(), Status::NotFound),
        };
        Self {
            path_input,
            status,
            rx: None,
        }
    }

    fn start_install(&mut self, install: Install) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.status = Status::Installing(0.15, "Preparing DeusEx.exe...".into());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Progress(0.40, "Stopping running DeusEx.exe...".into()));
            stop_running_game();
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

        paint_background(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(20.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("DEUS EXE")
                            .font(heading_font(22.0))
                            .color(CYAN),
                    );
                    ui.label(RichText::new("INSTALLER").font(mono(13.0)).color(DIM));
                });
                ui.add_space(10.0);

                egui::Frame::new()
                    .fill(PANEL)
                    .stroke(Stroke::new(1.0_f32, LINE_HI))
                    .inner_margin(16.0)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new("GAME DIRECTORY").font(mono(11.0)).color(DIM));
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
                                self.status = if Install::open(&dir).is_some() {
                                    Status::Ready
                                } else {
                                    Status::Error(format!(
                                        "No System\\DeusEx.exe found in '{}'.",
                                        dir.display()
                                    ))
                                };
                            }
                        });

                        ui.add_space(16.0);
                        match &self.status {
                            Status::Ready | Status::NotFound => {
                                if matches!(self.status, Status::NotFound) {
                                    ui.label(
                                        RichText::new(
                                            "Deus Ex not auto-detected. Browse to your game folder.",
                                        )
                                        .color(AMBER),
                                    );
                                    ui.add_space(10.0);
                                } else {
                                    ui.label(
                                        RichText::new("Ready to install DeusEx.exe.")
                                            .color(TEXT),
                                    );
                                    ui.add_space(10.0);
                                }
                                let dir = PathBuf::from(self.path_input.trim());
                                let valid = Install::open(&dir);
                                let btn = egui::Button::new(
                                    RichText::new("INSTALL").color(BG).strong(),
                                )
                                .fill(AMBER);
                                if ui.add_enabled(valid.is_some(), btn).clicked()
                                    && let Some(install) = valid
                                {
                                    self.start_install(install);
                                }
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
                                        std::process::exit(0);
                                    }
                                    if ui.button("Close").clicked() {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                        std::process::exit(0);
                                    }
                                });
                            }
                            Status::Error(err) => {
                                ui.label(RichText::new(err).color(RED));
                                ui.add_space(10.0);
                                let dir = PathBuf::from(self.path_input.trim());
                                if let Some(install) = Install::open(&dir)
                                    && ui.button("INSTALL").clicked()
                                {
                                    self.start_install(install);
                                }
                            }
                        }
                    });
            });
        paint_scanlines(ctx);
    }
}

/// Stops any running `DeusEx.exe` on Windows so the target file is unlocked.
fn stop_running_game() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/IM", "DeusEx.exe", "/T"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        std::thread::sleep(std::time::Duration::from_millis(250));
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
    for attempt in 0..6 {
        if std::fs::write(target_exe, payload).is_ok() {
            return Ok(());
        }
        if attempt < 5 {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
    // Windows allows renaming a locked exe aside even when direct overwrite fails.
    let old = target_exe.with_file_name("DeusEx.exe.old");
    let _ = std::fs::remove_file(&old);
    if target_exe.is_file() && std::fs::rename(target_exe, &old).is_ok() {
        return std::fs::write(target_exe, payload)
            .map_err(|e| format!("Could not write {}: {e}", target_exe.display()));
    }
    std::fs::write(target_exe, payload)
        .map_err(|e| format!("Could not write {}: {e} (close Steam / DeusEx.exe first)", target_exe.display()))
}

fn open_url(url: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

fn center_position() -> Option<egui::Pos2> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        let w = GetSystemMetrics(SM_CXSCREEN) as f32;
        let h = GetSystemMetrics(SM_CYSCREEN) as f32;
        if w > WINDOW_SIZE[0] && h > WINDOW_SIZE[1] {
            return Some(egui::pos2((w - WINDOW_SIZE[0]) * 0.5, (h - WINDOW_SIZE[1]) * 0.5));
        }
    }
    None
}

fn heading_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("heading".into()))
}

fn mono(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Monospace)
}

fn install_fonts(ctx: &egui::Context) {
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
}

fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();
    let input = Color32::from_rgb(4, 9, 16);
    let ghost = Color32::from_rgba_unmultiplied(92, 170, 255, 10);
    let stroke = |color| Stroke::new(1.0_f32, color);
    let sharp = egui::CornerRadius::ZERO;

    visuals.dark_mode = true;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = PANEL;
    visuals.window_stroke = stroke(LINE_HI);
    visuals.window_corner_radius = sharp;
    visuals.menu_corner_radius = sharp;
    visuals.extreme_bg_color = input;
    visuals.faint_bg_color = PANEL_2;
    visuals.code_bg_color = input;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = CYAN;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(92, 170, 255, 48);
    visuals.selection.stroke = stroke(PHOS);

    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = PANEL;
    w.noninteractive.weak_bg_fill = PANEL;
    w.noninteractive.bg_stroke = stroke(LINE);
    w.noninteractive.fg_stroke = stroke(TEXT);
    w.inactive.bg_fill = PANEL_2;
    w.inactive.weak_bg_fill = ghost;
    w.inactive.bg_stroke = stroke(LINE_HI);
    w.inactive.fg_stroke = stroke(TEXT);
    w.hovered.bg_fill = Color32::from_rgba_unmultiplied(92, 170, 255, 36);
    w.hovered.weak_bg_fill = Color32::from_rgba_unmultiplied(92, 170, 255, 30);
    w.hovered.bg_stroke = stroke(PHOS);
    w.hovered.fg_stroke = stroke(PHOS);
    w.active.bg_fill = Color32::from_rgba_unmultiplied(92, 170, 255, 70);
    w.active.weak_bg_fill = Color32::from_rgba_unmultiplied(92, 170, 255, 60);
    w.active.bg_stroke = stroke(AMBER);
    w.active.fg_stroke = stroke(AMBER);
    w.open.bg_fill = PANEL_2;
    w.open.weak_bg_fill = PANEL_2;
    w.open.bg_stroke = stroke(LINE_HI);
    w.open.fg_stroke = stroke(TEXT);
    for state in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        state.corner_radius = sharp;
    }

    style.visuals = visuals;
    ctx.set_theme(egui::Theme::Dark);
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size = egui::vec2(36.0, 28.0);
    for (text_style, font) in [
        (egui::TextStyle::Heading, heading_font(26.0)),
        (egui::TextStyle::Body, mono(12.5)),
        (egui::TextStyle::Button, mono(12.0)),
        (egui::TextStyle::Small, mono(10.5)),
        (egui::TextStyle::Monospace, mono(12.0)),
    ] {
        style.text_styles.insert(text_style, font);
    }
    ctx.set_style(style);
}

fn tiled(
    ctx: &egui::Context,
    name: &'static str,
    size: [usize; 2],
    pixels: Vec<Color32>,
) -> egui::TextureHandle {
    let id = egui::Id::new(name);
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return handle;
    }
    let options = egui::TextureOptions {
        wrap_mode: egui::TextureWrapMode::Repeat,
        ..egui::TextureOptions::NEAREST
    };
    ctx.load_texture(name, egui::ColorImage { size, pixels }, options)
        .tap(|h| ctx.data_mut(|d| d.insert_temp(id, h.clone())))
}

trait Tap: Sized {
    fn tap(self, f: impl FnOnce(&Self)) -> Self {
        f(&self);
        self
    }
}
impl<T> Tap for T {}

fn paint_tiled(painter: &egui::Painter, texture: &egui::TextureHandle, rect: egui::Rect, tile: egui::Vec2) {
    let uv = egui::Rect::from_min_max(
        egui::pos2(0.0, 0.0),
        egui::pos2(rect.width() / tile.x, rect.height() / tile.y),
    );
    painter.image(texture.id(), rect, uv, Color32::WHITE);
}

fn paint_background(ctx: &egui::Context) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.rect_filled(rect, 0.0, BG);
    let line = Color32::from_rgba_unmultiplied(92, 170, 255, 7);
    let mut cell = vec![Color32::TRANSPARENT; 48 * 48];
    for i in 0..48 {
        cell[i] = line;
        cell[i * 48] = line;
    }
    let grid = tiled(ctx, "grid_tile", [48, 48], cell);
    paint_tiled(&painter, &grid, rect, egui::vec2(48.0, 48.0));
}

fn paint_scanlines(ctx: &egui::Context) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("scanlines"),
    ));
    let mut rows = vec![Color32::TRANSPARENT; 3];
    rows[0] = Color32::from_rgba_unmultiplied(0, 0, 0, 38);
    let lines = tiled(ctx, "scan_tile", [1, 3], rows);
    paint_tiled(&painter, &lines, rect, egui::vec2(1.0, 3.0));
}

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(WINDOW_SIZE)
        .with_resizable(false)
        .with_maximize_button(false)
        .with_icon(eframe::icon_data::from_png_bytes(ICON).unwrap_or_default());
    if let Some(pos) = center_position() {
        viewport = viewport.with_position(pos);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let res = eframe::run_native(
        "Deus Exe Installer",
        options,
        Box::new(|cc| Ok(Box::new(InstallerApp::new(cc)))),
    );
    std::process::exit(if res.is_ok() { 0 } else { 1 });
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
