//! Launch sequence: a beam opens a bay across the window, a progress bar
//! fills while boot lines type out, then a flash hands off to the game.

use crate::*;

pub(crate) const DURATION: f32 = 2.6;

const LINES: [&str; 5] = [
    "MOUNTING SYSTEM PACKAGES",
    "LOADING AUGMENTATION CORE",
    "CALIBRATING NANOTECH",
    "LINKING INFOLINK",
    "HANDOFF: DEUS EX",
];

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}

fn span(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

fn blue(alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(110, 190, 255, (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

impl App {
    pub(crate) fn begin_launch(&mut self, ctx: &egui::Context, safe: bool) {
        if self.launching.is_none() && self.install.is_some() {
            self.launching = Some((ctx.input(|i| i.time), safe));
        } else if self.install.is_none() {
            self.launch_game(safe);
        }
    }

    /// Paints the overlay; starts the game when the sequence ends.
    pub(crate) fn launch_overlay(&mut self, ctx: &egui::Context) {
        let Some((start, safe)) = self.launching else {
            return;
        };
        let t = (ctx.input(|i| i.time) - start) as f32;
        ctx.request_repaint();
        let screen = ctx.screen_rect();
        // Swallow clicks so nothing underneath fires mid-sequence.
        egui::Area::new(egui::Id::new("launch_block"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, egui::Sense::click_and_drag())
            });
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("launch_fx"),
        ));
        painter.rect_filled(
            screen,
            0.0,
            Color32::from_rgba_unmultiplied(2, 6, 14, (span(t, 0.0, 0.35) * 232.0) as u8),
        );

        let c = screen.center();
        // Beam: a hairline widens, then opens into the bay.
        let beam_w = screen.width() * ease_out(span(t, 0.15, 0.7));
        let open = ease_out(span(t, 0.7, 1.15));
        let bay_h = 250.0 * open;
        if t < 1.15 {
            let h = 2.0 + 6.0 * (1.0 - open);
            let r = egui::Rect::from_center_size(c, egui::vec2(beam_w, h));
            painter.rect_filled(r.expand(10.0), 0.0, blue(0.08));
            painter.rect_filled(r.expand(4.0), 0.0, blue(0.25));
            painter.rect_filled(r, 0.0, Color32::from_rgb(225, 244, 255));
        }
        if open > 0.0 {
            let bay = egui::Rect::from_center_size(c, egui::vec2(screen.width() * 0.62, bay_h));
            painter.rect_filled(bay, 0.0, Color32::from_rgba_unmultiplied(4, 14, 30, 235));
            painter.rect_stroke(
                bay,
                0.0,
                Stroke::new(1.5f32, blue(0.9)),
                egui::StrokeKind::Inside,
            );
            corner_ticks(&painter, bay, Color32::from_rgb(225, 244, 255));
            // Light shafts rising from the bay edges.
            for i in 0..14 {
                let x = bay.left() + bay.width() * (i as f32 + 0.5) / 14.0;
                let pulse = 0.5 + 0.5 * ((t * 7.0 + i as f32 * 1.7).sin());
                let len = 60.0 + 90.0 * pulse * open;
                painter.line_segment(
                    [egui::pos2(x, bay.top()), egui::pos2(x, bay.top() - len)],
                    Stroke::new(1.0f32, blue(0.18 * pulse)),
                );
                painter.line_segment(
                    [
                        egui::pos2(x, bay.bottom()),
                        egui::pos2(x, bay.bottom() + len),
                    ],
                    Stroke::new(1.0f32, blue(0.18 * pulse)),
                );
            }
            if open > 0.85 {
                let progress = span(t, 1.1, 2.3);
                let shown = ((progress * LINES.len() as f32).ceil() as usize).min(LINES.len());
                let left = bay.left() + 28.0;
                painter.text(
                    egui::pos2(left, bay.top() + 22.0),
                    egui::Align2::LEFT_TOP,
                    "DEUS EX // LAUNCH SEQUENCE",
                    heading_font(16.0),
                    Color32::from_rgb(225, 244, 255),
                );
                for (i, line) in LINES.iter().take(shown).enumerate() {
                    let done = i + 1 < shown || progress >= 1.0;
                    painter.text(
                        egui::pos2(left, bay.top() + 62.0 + i as f32 * 20.0),
                        egui::Align2::LEFT_TOP,
                        format!("[{}] {line}", if done { " OK " } else { " .. " }),
                        mono(12.0),
                        if done { blue(1.0) } else { AMBER },
                    );
                }
                let bar = egui::Rect::from_min_size(
                    egui::pos2(left, bay.bottom() - 46.0),
                    egui::vec2(bay.width() - 56.0, 14.0),
                );
                painter.rect_stroke(
                    bar,
                    0.0,
                    Stroke::new(1.0f32, blue(0.7)),
                    egui::StrokeKind::Inside,
                );
                let fill = egui::Rect::from_min_size(
                    bar.min,
                    egui::vec2(bar.width() * progress, bar.height()),
                )
                .shrink(2.0);
                painter.rect_filled(fill, 0.0, blue(0.95));
                painter.rect_filled(
                    egui::Rect::from_center_size(
                        egui::pos2(fill.right(), fill.center().y),
                        egui::vec2(18.0, 22.0),
                    ),
                    0.0,
                    blue(0.35),
                );
                painter.text(
                    bar.right_top() - egui::vec2(0.0, 6.0),
                    egui::Align2::RIGHT_BOTTOM,
                    format!(
                        "{:.0}%{}",
                        progress * 100.0,
                        if safe { "  SAFE MODE" } else { "" }
                    ),
                    mono(11.0),
                    blue(1.0),
                );
            }
        }
        // Closing flash.
        let flash = span(t, 2.3, DURATION);
        if flash > 0.0 {
            painter.rect_filled(screen, 0.0, blue(flash * flash));
        }
        if t >= DURATION {
            self.launching = None;
            self.launch_game(safe);
        }
    }
}
