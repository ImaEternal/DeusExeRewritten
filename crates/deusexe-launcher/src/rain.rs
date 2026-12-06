//! Digital rain behind the interface. Columns of glyphs fall at their own
//! speed with a bright head and a fading tail; a handful of columns keeps it
//! cheap enough to leave on.

use crate::*;

const GLYPHS: &[u8] = b"0123456789ABCDEF<>/\\|=+*:;#$%&";
const COLUMN_GAP: f32 = 40.0;
const CELL: f32 = 15.0;

struct Column {
    x: f32,
    head: f32,
    speed: f32,
    length: usize,
    seed: u32,
}

pub(crate) struct Rain {
    columns: Vec<Column>,
    height: f32,
    clock: f32,
}

/// Small deterministic hash; the rain needs variety, not randomness.
fn mix(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^ (value >> 16)
}

impl Rain {
    pub(crate) fn new(width: f32, height: f32) -> Self {
        let count = (width / COLUMN_GAP) as u32;
        let columns = (0..count)
            .map(|index| {
                let hash = mix(index + 1);
                Column {
                    x: index as f32 * COLUMN_GAP + 8.0,
                    head: (hash % 1000) as f32 / 1000.0 * height,
                    speed: 28.0 + (mix(hash) % 70) as f32,
                    length: 5 + (mix(hash ^ 0x55) % 6) as usize,
                    seed: hash,
                }
            })
            .collect();
        Self {
            columns,
            height,
            clock: 0.0,
        }
    }

    pub(crate) fn step(&mut self, dt: f32) {
        self.clock += dt;
        let reach = self.height + 16.0 * CELL;
        for column in &mut self.columns {
            column.head += column.speed * dt;
            if column.head > reach {
                column.head = -(column.length as f32) * CELL;
                column.seed = mix(column.seed);
            }
        }
    }

    pub(crate) fn paint(&self, ctx: &egui::Context) {
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("rain"),
        ));
        let font = mono(12.0);
        // Glyphs change a few times a second, not every frame.
        let flicker = (self.clock * 4.0) as u32;
        for column in &self.columns {
            for step in 0..column.length {
                let y = column.head - step as f32 * CELL;
                if y < -CELL || y > self.height {
                    continue;
                }
                let glyph = GLYPHS[(mix(column.seed
                    ^ (step as u32 * 31)
                    ^ if step == 0 { flicker } else { 0 })
                    as usize)
                    % GLYPHS.len()] as char;
                let fade = 1.0 - step as f32 / column.length as f32;
                let color = if step == 0 {
                    Color32::from_rgba_unmultiplied(200, 232, 255, 80)
                } else {
                    Color32::from_rgba_unmultiplied(70, 150, 255, (fade * fade * 46.0) as u8)
                };
                painter.text(
                    egui::pos2(column.x, y),
                    egui::Align2::LEFT_TOP,
                    glyph,
                    font.clone(),
                    color,
                );
            }
        }
    }
}
