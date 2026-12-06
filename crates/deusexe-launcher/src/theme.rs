//! Colours, fonts and egui styling: a dim phosphor-green terminal with cyan
//! data and amber for the one thing to press.
//!
//! Neutrals are tinted green rather than grey, and nothing is pure black or
//! white, so the glow colours read as light on a dark room.

use crate::*;

pub(crate) const BG: Color32 = Color32::from_rgb(3, 7, 14);
pub(crate) const PANEL: Color32 = Color32::from_rgb(7, 13, 24);
pub(crate) const PANEL_2: Color32 = Color32::from_rgb(10, 19, 34);
pub(crate) const LINE: Color32 = Color32::from_rgb(24, 50, 86);
pub(crate) const LINE_HI: Color32 = Color32::from_rgb(46, 100, 170);
pub(crate) const TEXT: Color32 = Color32::from_rgb(190, 210, 232);
pub(crate) const DIM: Color32 = Color32::from_rgb(104, 128, 160);
pub(crate) const PHOS: Color32 = Color32::from_rgb(92, 170, 255);
pub(crate) const CYAN: Color32 = Color32::from_rgb(140, 218, 255);
pub(crate) const AMBER: Color32 = Color32::from_rgb(255, 176, 60);
pub(crate) const GREEN: Color32 = PHOS;
pub(crate) const RED: Color32 = Color32::from_rgb(255, 86, 110);

/// Family for headings and the big numerals.
pub(crate) fn heading_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("heading".into()))
}

/// Terminal text: the whole interface is monospace, headings aside.
pub(crate) fn mono(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Monospace)
}

pub(crate) fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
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
        .insert(0, "chakra".to_owned());
    fonts.families.insert(
        egui::FontFamily::Name("heading".into()),
        vec!["orbitron".to_owned(), "chakra".to_owned()],
    );
    ctx.set_fonts(fonts);
}

pub(crate) fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();
    let input = Color32::from_rgb(4, 9, 16);
    let ghost = Color32::from_rgba_unmultiplied(92, 170, 255, 10);
    let stroke = |color| Stroke::new(1.0f32, color);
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
    style.spacing.scroll.floating = true;
    style.spacing.scroll.bar_width = 6.0;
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

/// A small texture tiled across the screen: one quad instead of hundreds of
/// line segments, tessellated every frame.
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
    let handle = ctx.load_texture(name, egui::ColorImage { size, pixels }, options);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    handle
}

fn paint_tiled(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    rect: egui::Rect,
    tile: egui::Vec2,
) {
    let uv = egui::Rect::from_min_max(
        egui::pos2(0.0, 0.0),
        egui::pos2(rect.width() / tile.x, rect.height() / tile.y),
    );
    painter.image(texture.id(), rect, uv, Color32::WHITE);
}

/// Dark field and a faint grid; the rain is painted over it.
pub(crate) fn paint_background(ctx: &egui::Context) {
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

/// Scanlines over everything, so panels and rain share one CRT texture.
pub(crate) fn paint_scanlines(ctx: &egui::Context) {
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
