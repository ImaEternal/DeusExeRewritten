use std::f32::consts::{FRAC_PI_2, PI};

use crate::*;

#[derive(Clone, Copy)]
pub(crate) enum Icon {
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
    Chat,
    Globe,
    Cart,
    Book,
}

pub(crate) fn icon_for(title: &str) -> Icon {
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

pub(crate) fn paint_icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    paint_icon_at(ui.painter(), icon, rect, color);
}

pub(crate) fn paint_icon_at(painter: &egui::Painter, icon: Icon, rect: egui::Rect, color: Color32) {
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
        Icon::Chat => {
            let body = egui::Rect::from_center_size(
                c - egui::vec2(0.0, r * 0.15),
                egui::vec2(r * 1.8, r * 1.3),
            );
            painter.rect_stroke(body, 2.0, stroke, egui::StrokeKind::Inside);
            painter.line_segment(
                [
                    egui::pos2(c.x - r * 0.5, body.bottom()),
                    egui::pos2(c.x - r * 0.7, rect.bottom()),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - r * 0.7, rect.bottom()),
                    egui::pos2(c.x - r * 0.1, body.bottom()),
                ],
                stroke,
            );
        }
        Icon::Globe => {
            painter.circle_stroke(c, r * 0.9, stroke);
            painter.line_segment(
                [
                    egui::pos2(c.x - r * 0.9, c.y),
                    egui::pos2(c.x + r * 0.9, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x, c.y - r * 0.9),
                    egui::pos2(c.x, c.y + r * 0.9),
                ],
                stroke,
            );
            let points: Vec<_> = (0..=16)
                .map(|i| {
                    let a = i as f32 / 16.0 * 2.0 * PI;
                    egui::pos2(c.x + a.cos() * r * 0.4, c.y + a.sin() * r * 0.9)
                })
                .collect();
            painter.add(egui::Shape::line(points, stroke));
        }
        Icon::Cart => {
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(rect.left(), rect.top() + r * 0.2),
                    egui::pos2(rect.left() + r * 0.4, rect.top() + r * 0.2),
                    egui::pos2(rect.left() + r * 0.7, rect.bottom() - r * 0.5),
                    egui::pos2(rect.right() - r * 0.2, rect.bottom() - r * 0.5),
                    egui::pos2(rect.right(), rect.top() + r * 0.5),
                    egui::pos2(rect.left() + r * 0.5, rect.top() + r * 0.5),
                ],
                stroke,
            ));
            for x in [rect.left() + r * 0.8, rect.right() - r * 0.3] {
                painter.circle_filled(egui::pos2(x, rect.bottom() - r * 0.1), r * 0.15, color);
            }
        }
        Icon::Book => {
            let top = rect.top() + r * 0.2;
            let bottom = rect.bottom() - r * 0.1;
            for (a, b) in [(rect.left(), c.x), (c.x, rect.right())] {
                painter.line_segment([egui::pos2(a, top), egui::pos2(a, bottom)], stroke);
                painter.line_segment([egui::pos2(b, top), egui::pos2(b, bottom)], stroke);
                painter.line_segment([egui::pos2(a, top), egui::pos2(b, top)], stroke);
                painter.line_segment([egui::pos2(a, bottom), egui::pos2(b, bottom)], stroke);
            }
        }
        Icon::Gear => {
            painter.circle_stroke(c, r * 0.45, stroke);
            for angle in [0.0f32, FRAC_PI_2, PI, 3.0 * FRAC_PI_2] {
                let dir = egui::vec2(angle.cos(), angle.sin());
                painter.line_segment([c + dir * r * 0.45, c + dir * r * 0.95], stroke);
            }
        }
    }
}

pub(crate) fn shorten_path(path: &str, max: usize) -> String {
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

pub(crate) struct ModCard<'a> {
    pub(crate) name: &'a str,
    pub(crate) detail: &'a str,
    pub(crate) active: bool,
    pub(crate) removable: bool,
    pub(crate) exe: Option<&'a Path>,
}

pub(crate) enum CardAction {
    Use,
    Remove,
    Run(PathBuf),
}

/// Draws one mod row and reports what the user asked for.
pub(crate) fn mod_card(ui: &mut Ui, card: ModCard) -> Option<CardAction> {
    let mut action = None;
    egui::Frame::new()
        .fill(PANEL_2)
        .stroke(Stroke::new(1.0f32, LINE))
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(card.name).strong().size(15.0));
                    ui.label(RichText::new(card.detail).color(DIM).size(10.0));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if card.active {
                        ui.label(RichText::new("ACTIVE").color(GREEN).size(10.0));
                    } else if ui.button("USE").clicked() {
                        action = Some(CardAction::Use);
                    }
                    if let Some(exe) = card.exe
                        && ui.button("RUN EXE").clicked()
                    {
                        action = Some(CardAction::Run(exe.to_path_buf()));
                    }
                    if card.removable
                        && ui
                            .add(egui::Button::new(RichText::new("REMOVE").color(RED)))
                            .clicked()
                    {
                        action = Some(CardAction::Remove);
                    }
                });
            });
        });
    ui.add_space(6.0);
    action
}

/// Corner ticks on a framed area: the only decoration the frames carry.
pub(crate) fn corner_ticks(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let stroke = Stroke::new(1.5f32, color);
    let len = 9.0;
    for (corner, dx, dy) in [
        (rect.left_top(), 1.0, 1.0),
        (rect.right_top(), -1.0, 1.0),
        (rect.left_bottom(), 1.0, -1.0),
        (rect.right_bottom(), -1.0, -1.0),
    ] {
        painter.line_segment([corner, corner + egui::vec2(len * dx, 0.0)], stroke);
        painter.line_segment([corner, corner + egui::vec2(0.0, len * dy)], stroke);
    }
}

/// A titled section: hairline frame, corner ticks, `NN // TITLE` header.
pub(crate) fn panel(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_space(6.0);
    let response = egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(7, 13, 24, 236))
        .stroke(Stroke::new(1.0f32, LINE))
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                paint_icon(ui, icon_for(title), 13.0, PHOS);
                ui.label(RichText::new(title).font(mono(11.0)).strong().color(PHOS));
            });
            ui.add_space(2.0);
            ui.separator();
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.spacing_mut().interact_size.y = 20.0;
            add(ui);
        });
    corner_ticks(ui.painter(), response.response.rect, LINE_HI);
}

pub(crate) fn detail_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(96.0, 18.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).color(DIM).size(10.5));
            },
        );
        ui.label(RichText::new(value).color(TEXT).size(12.0));
    });
}

/// A label column plus whatever controls the setting needs.
pub(crate) fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(118.0, 22.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).color(DIM).size(11.0));
            },
        );
        add(ui);
    });
}

/// Left-rail entry: full tint and a `>` prompt when selected, no side bar.
pub(crate) fn nav_item(
    ui: &mut Ui,
    tab: &mut Tab,
    value: Tab,
    index: usize,
    label: &str,
    icon: Icon,
) {
    let selected = *tab == value;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), egui::Sense::click());
    let color = if selected {
        PHOS
    } else if response.hovered() {
        TEXT
    } else {
        DIM
    };
    if selected {
        ui.painter()
            .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(92, 170, 255, 26));
        ui.painter().rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0f32, LINE_HI),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(92, 170, 255, 10));
    }
    let y = rect.center().y;
    ui.painter().text(
        egui::pos2(rect.left() + 10.0, y),
        egui::Align2::LEFT_CENTER,
        if selected { ">" } else { " " },
        mono(12.0),
        AMBER,
    );
    paint_icon_at(
        ui.painter(),
        icon,
        egui::Rect::from_center_size(egui::pos2(rect.left() + 34.0, y), egui::vec2(14.0, 14.0)),
        color,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 52.0, y),
        egui::Align2::LEFT_CENTER,
        format!("{index:02} {label}"),
        mono(12.0),
        color,
    );
    if response.clicked() {
        *tab = value;
    }
}

/// The one button that matters on a screen: solid amber, inset to its own
/// box. Emphasis comes from a hairline border that pulses slowly, not from a
/// halo spilling over its neighbours.
pub(crate) fn primary_button(ui: &mut Ui, label: &str, enabled: bool) -> egui::Response {
    let size = egui::vec2(ui.available_width(), 52.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let pulse = 0.5 + 0.5 * (ui.input(|i| i.time) as f32 * 2.0).sin();
    if enabled {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(80));
    }
    let fill = match (enabled, response.hovered()) {
        (false, _) => Color32::from_rgb(52, 46, 34),
        (_, true) => Color32::from_rgb(255, 198, 96),
        _ => Color32::from_rgb(245, 170, 56),
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    let edge = if enabled {
        Color32::from_rgba_unmultiplied(255, 232, 180, (110.0 + 120.0 * pulse) as u8)
    } else {
        LINE
    };
    ui.painter().rect_stroke(
        rect.shrink(3.0),
        0.0,
        Stroke::new(1.0f32, edge),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        heading_font(17.0),
        if enabled { BG } else { DIM },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Quiet amber button for ordinary confirmations (save, apply).
pub(crate) fn amber_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).font(mono(12.0)).strong().color(BG))
            .fill(Color32::from_rgb(245, 170, 56))
            .stroke(Stroke::NONE)
            .min_size(egui::vec2(180.0, 32.0)),
    )
}

/// A labelled status lamp for the rail footer.
pub(crate) fn lamp(ui: &mut Ui, ok: bool, label: &str) -> egui::Response {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 3.0, if ok { PHOS } else { RED });
        ui.label(RichText::new(label).size(10.0).color(DIM));
    })
    .response
}

/// A small boxed status word such as INSTALLED or MISSING.
pub(crate) fn chip(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .stroke(Stroke::new(1.0f32, color))
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).font(mono(9.5)).strong().color(color));
        });
}

/// One numbered step: number, title and status chip on top, then a
/// description and whatever controls the step needs.
pub(crate) fn step_card(
    ui: &mut Ui,
    number: usize,
    title: &str,
    status: (&str, Color32),
    blurb: &str,
    add: impl FnOnce(&mut Ui),
) {
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(PANEL_2)
        .stroke(Stroke::new(1.0f32, LINE))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{number:02}"))
                        .font(heading_font(20.0))
                        .color(LINE_HI),
                );
                ui.label(RichText::new(title).color(TEXT).size(14.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    chip(ui, status.0, status.1);
                });
            });
            ui.label(RichText::new(blurb).color(DIM).size(11.5));
            ui.spacing_mut().item_spacing.y = 4.0;
            add(ui);
        });
}
