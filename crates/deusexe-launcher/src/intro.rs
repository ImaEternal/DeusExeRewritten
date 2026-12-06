//! First-run sequence: the screen goes dark, a greeting types out, a fake
//! login fills in, then the launcher fades up. Any click skips it.

use crate::*;

const DURATION: f32 = 8.0;
const FADE: f32 = 0.8;

/// The first `chars` characters of `text`, as typing progress.
fn typed(text: &str, t: f32, start: f32, per_second: f32) -> &str {
    let count = ((t - start).max(0.0) * per_second) as usize;
    match text.char_indices().nth(count) {
        Some((end, _)) => &text[..end],
        None => text,
    }
}

impl App {
    /// Draws the intro over everything; no-op once it has finished.
    pub(crate) fn intro_overlay(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if self.intro_pending {
            self.intro_pending = false;
            self.intro = Some(now);
            if std::env::var_os("DEUSEXE_INTRO").is_none() {
                mark_intro_seen(&self.config_path);
            }
        }
        let Some(start) = self.intro else {
            return;
        };
        let t = (now - start) as f32;
        let screen = ctx.screen_rect();
        let skip = egui::Area::new(egui::Id::new("intro_block"))
            .order(egui::Order::Tooltip)
            .fixed_pos(screen.min)
            .show(ctx, |ui| ui.allocate_rect(screen, egui::Sense::click()))
            .inner
            .clicked();
        if skip || t >= DURATION {
            self.intro = None;
            return;
        }
        ctx.request_repaint();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("intro_fx"),
        ));
        let fade = ((DURATION - t) / FADE).clamp(0.0, 1.0);
        painter.rect_filled(screen, 0.0, BG.gamma_multiply(fade));
        let ink = |color: Color32| color.gamma_multiply(fade);
        let c = screen.center();
        let cursor = if ((t * 2.4) as u32).is_multiple_of(2) {
            "_"
        } else {
            " "
        };

        let greeting = typed("welcome, JC denton", t, 0.6, 14.0);
        let greeted = t > 0.6 + 18.0 / 14.0;
        painter.text(
            egui::pos2(c.x, c.y - if t > 2.6 { 110.0 } else { 0.0 }),
            egui::Align2::CENTER_CENTER,
            format!("{greeting}{}", if greeted && t > 2.6 { "" } else { cursor }),
            heading_font(30.0),
            ink(TEXT),
        );
        if t < 2.6 {
            return;
        }

        let left = c.x - 170.0;
        let mut y = c.y - 40.0;
        let user = typed("JC DENTON", t, 2.8, 12.0);
        painter.text(
            egui::pos2(left, y),
            egui::Align2::LEFT_CENTER,
            format!("user      {user}"),
            mono(14.0),
            ink(PHOS),
        );
        y += 32.0;
        let dots = "*".repeat(((t - 4.0).max(0.0) * 9.0) as usize);
        let dots = &dots[..dots.len().min(12)];
        if t > 4.0 {
            painter.text(
                egui::pos2(left, y),
                egui::Align2::LEFT_CENTER,
                format!("password  {dots}"),
                mono(14.0),
                ink(PHOS),
            );
        }
        y += 40.0;
        if t > 5.2 {
            let progress = ((t - 5.2) / 1.4).clamp(0.0, 1.0);
            let bar = egui::Rect::from_min_size(egui::pos2(left, y), egui::vec2(340.0, 8.0));
            painter.rect_stroke(
                bar,
                0.0,
                Stroke::new(1.0f32, ink(LINE_HI)),
                egui::StrokeKind::Inside,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(bar.min, egui::vec2(bar.width() * progress, 8.0)),
                0.0,
                ink(PHOS),
            );
            painter.text(
                egui::pos2(left, y + 24.0),
                egui::Align2::LEFT_CENTER,
                if progress < 1.0 {
                    "checking clearance"
                } else {
                    "access granted"
                },
                mono(12.0),
                ink(if progress < 1.0 { DIM } else { CYAN }),
            );
        }
    }
}
