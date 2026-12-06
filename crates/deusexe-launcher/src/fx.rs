//! Augmentation cosmetics for the Profile model.
//!
//! Each active augmentation in the save paints a small effect over the
//! software-rendered pawn, so the preview shows what the player had running
//! when they saved. Everything works on the finished frame: a coverage mask
//! from the alpha channel, then additive glows, so effects stay cheap and do
//! not touch the mesh rasterizer.

use egui::{Color32, ColorImage};

/// Classes with a visible effect; installed-but-idle augmentations draw nothing.
pub(crate) const VISIBLE: [&str; 17] = [
    "AugCloak",
    "AugShield",
    "AugBallistic",
    "AugEMP",
    "AugEnviro",
    "AugDefense",
    "AugRadarTrans",
    "AugLight",
    "AugVision",
    "AugTarget",
    "AugHealing",
    "AugSpeed",
    "AugCombat",
    "AugMuscle",
    "AugPower",
    "AugHeartLung",
    "AugDrone",
];

/// Where the pawn sits in the frame, found once per call from the alpha mask.
struct Body {
    width: usize,
    height: usize,
    top: f32,
    bottom: f32,
    centre_x: f32,
}

impl Body {
    fn find(image: &ColorImage) -> Option<Self> {
        let [width, height] = image.size;
        let mut top = None;
        let mut bottom = 0;
        for y in 0..height {
            let row = &image.pixels[y * width..(y + 1) * width];
            if row.iter().any(|p| p.a() > 24) {
                top.get_or_insert(y);
                bottom = y;
            }
        }
        let top = top?;
        // The head is the first few rows; its centre column anchors the face.
        let (mut sum, mut count) = (0usize, 0usize);
        for y in top..(top + 10).min(height) {
            for x in 0..width {
                if image.pixels[y * width + x].a() > 24 {
                    sum += x;
                    count += 1;
                }
            }
        }
        Some(Self {
            width,
            height,
            top: top as f32,
            bottom: bottom as f32,
            centre_x: sum as f32 / count.max(1) as f32,
        })
    }

    fn at(&self, fraction: f32) -> f32 {
        self.top + (self.bottom - self.top) * fraction
    }

    /// Leftmost and rightmost covered column on a row, for the arms.
    fn span(&self, image: &ColorImage, y: f32) -> (f32, f32) {
        let y = (y as usize).min(self.height - 1);
        let row = &image.pixels[y * self.width..(y + 1) * self.width];
        let first = row.iter().position(|p| p.a() > 24).unwrap_or(0);
        let last = row
            .iter()
            .rposition(|p| p.a() > 24)
            .unwrap_or(self.width - 1);
        (first as f32, last as f32)
    }
}

fn add(image: &mut ColorImage, x: usize, y: usize, rgb: [f32; 3], strength: f32) {
    let [width, height] = image.size;
    if x >= width || y >= height || strength <= 0.0 {
        return;
    }
    let pixel = &mut image.pixels[y * width + x];
    let strength = strength.min(1.0);
    let lift = |old: u8, new: f32| (old as f32 + new * strength * 255.0).min(255.0) as u8;
    *pixel = Color32::from_rgba_premultiplied(
        lift(pixel.r(), rgb[0]),
        lift(pixel.g(), rgb[1]),
        lift(pixel.b(), rgb[2]),
        pixel.a().max((strength * 255.0) as u8),
    );
}

fn glow(image: &mut ColorImage, cx: f32, cy: f32, radius: f32, rgb: [f32; 3], strength: f32) {
    let r = radius.ceil() as i32;
    for dy in -r..=r {
        for dx in -r..=r {
            let distance = ((dx * dx + dy * dy) as f32).sqrt() / radius;
            if distance < 1.0 {
                let falloff = (1.0 - distance).powi(2);
                let (x, y) = (cx as i32 + dx, cy as i32 + dy);
                if x >= 0 && y >= 0 {
                    add(image, x as usize, y as usize, rgb, falloff * strength);
                }
            }
        }
    }
}

/// Coloured halo hugging the silhouette: a blurred copy of the mask, with the
/// body itself left clear so the model underneath stays readable.
fn aura(image: &mut ColorImage, rgb: [f32; 3], strength: f32, spread: usize) {
    let [width, height] = image.size;
    let mask: Vec<f32> = image
        .pixels
        .iter()
        .map(|p| if p.a() > 24 { 1.0 } else { 0.0 })
        .collect();
    let blur = box_blur(
        &box_blur(&mask, width, height, spread),
        width,
        height,
        spread,
    );
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            if mask[index] == 0.0 {
                add(image, x, y, rgb, (blur[index] * 2.4).min(1.0) * strength);
            }
        }
    }
}

fn box_blur(source: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    let window = (radius * 2 + 1) as f32;
    let mut across = vec![0.0; source.len()];
    for y in 0..height {
        let row = &source[y * width..(y + 1) * width];
        let mut sum: f32 = row.iter().take(radius + 1).sum();
        for x in 0..width {
            across[y * width + x] = sum / window;
            if x + radius + 1 < width {
                sum += row[x + radius + 1];
            }
            if x >= radius {
                sum -= row[x - radius];
            }
        }
    }
    let mut out = vec![0.0; source.len()];
    for x in 0..width {
        let mut sum: f32 = (0..=radius.min(height - 1))
            .map(|y| across[y * width + x])
            .sum();
        for y in 0..height {
            out[y * width + x] = sum / window;
            if y + radius + 1 < height {
                sum += across[(y + radius + 1) * width + x];
            }
            if y >= radius {
                sum -= across[(y - radius) * width + x];
            }
        }
    }
    out
}

/// Darkens the model and runs a scan ripple through it.
fn cloak(image: &mut ColorImage, time: f32) {
    let width = image.size[0];
    let phase = (time * 14.0) as usize;
    for (index, pixel) in image.pixels.iter_mut().enumerate() {
        if pixel.a() == 0 {
            continue;
        }
        let row = index / width;
        let ripple = (row / 2 + phase).is_multiple_of(9);
        let keep = if ripple { 0.62 } else { 0.24 };
        let tint = [0.55, 1.0, 0.95];
        *pixel = Color32::from_rgba_premultiplied(
            (pixel.r() as f32 * keep * tint[0]) as u8,
            (pixel.g() as f32 * keep * tint[1] + if ripple { 40.0 } else { 0.0 }) as u8,
            (pixel.b() as f32 * keep * tint[2] + if ripple { 36.0 } else { 0.0 }) as u8,
            (pixel.a() as f32 * if ripple { 0.7 } else { 0.4 }) as u8,
        );
    }
}

/// Faded amber copies trailing behind the model.
fn speed_trail(image: &mut ColorImage) {
    let [width, height] = image.size;
    let original = image.pixels.clone();
    for (step, strength) in [(7usize, 0.34f32), (15, 0.2), (24, 0.1)] {
        for y in 0..height {
            for x in step..width {
                let ghost = original[y * width + x];
                if ghost.a() > 24 && image.pixels[y * width + x - step].a() == 0 {
                    add(
                        image,
                        x - step,
                        y,
                        [1.0, 0.62, 0.15],
                        strength * ghost.a() as f32 / 255.0,
                    );
                }
            }
        }
    }
}

fn rising(image: &mut ColorImage, body: &Body, time: f32) {
    for seed in 0..14 {
        let s = seed as f32;
        let lane = (s * 37.0) % 100.0 / 100.0;
        let progress = (time * (0.25 + (s * 13.0 % 7.0) / 40.0) + s * 0.31) % 1.0;
        let x = body.centre_x + (lane - 0.5) * body.width as f32 * 0.7;
        let y = body.bottom - progress * (body.bottom - body.top);
        glow(image, x, y, 3.0, [0.2, 1.0, 0.5], (1.0 - progress) * 0.9);
    }
}

fn rings(image: &mut ColorImage, body: &Body, time: f32) {
    let cy = body.at(0.32);
    for wave in 0..2 {
        let age = (time * 0.7 + wave as f32 * 0.5) % 1.0;
        let radius = 14.0 + age * body.width as f32 * 0.42;
        let steps = (radius * 6.0) as usize;
        for i in 0..steps {
            let angle = i as f32 / steps as f32 * std::f32::consts::TAU;
            let (x, y) = (
                body.centre_x + angle.cos() * radius,
                cy + angle.sin() * radius * 0.7,
            );
            if x >= 0.0 && y >= 0.0 {
                add(
                    image,
                    x as usize,
                    y as usize,
                    [1.0, 0.25, 0.2],
                    (1.0 - age) * 0.8,
                );
            }
        }
    }
}

/// Paints every effect for `active` augmentation classes onto `image`.
pub(crate) fn apply(image: &mut ColorImage, active: &[&str], time: f32) {
    if !active.iter().any(|class| VISIBLE.contains(class)) {
        return;
    }
    let Some(body) = Body::find(image) else {
        return;
    };
    let has = |class: &str| active.contains(&class);
    let pulse = 0.65 + 0.35 * (time * 3.0).sin();

    if has("AugSpeed") {
        speed_trail(image);
    }
    if has("AugCloak") {
        cloak(image, time);
    }
    for (class, rgb) in [
        ("AugBallistic", [1.0, 0.65, 0.15]),
        ("AugShield", [0.2, 0.55, 1.0]),
        ("AugEMP", [0.75, 0.35, 1.0]),
        ("AugEnviro", [0.2, 1.0, 0.45]),
        ("AugRadarTrans", [0.7, 0.75, 0.8]),
    ] {
        if has(class) {
            aura(image, rgb, 0.8 * pulse, 5);
        }
    }
    if has("AugDefense") {
        rings(image, &body, time);
    }
    if has("AugHealing") {
        rising(image, &body, time);
    }

    let head_y = body.at(0.05);
    let eye_y = body.at(0.052);
    if has("AugLight") {
        glow(image, body.centre_x, head_y, 46.0, [1.0, 0.95, 0.7], 0.55);
    }
    if has("AugVision") {
        for side in [-1.0, 1.0] {
            glow(
                image,
                body.centre_x + side * 5.5,
                eye_y,
                5.5,
                [0.4, 1.0, 0.6],
                1.0,
            );
        }
    }
    if has("AugTarget") {
        let (cx, cy) = (body.centre_x + 5.5, eye_y);
        for i in 0..40 {
            let angle = i as f32 / 40.0 * std::f32::consts::TAU;
            add(
                image,
                (cx + angle.cos() * 11.0) as usize,
                (cy + angle.sin() * 11.0) as usize,
                [1.0, 0.2, 0.2],
                0.9,
            );
        }
    }
    if has("AugCombat") || has("AugMuscle") {
        let y = body.at(0.36);
        let (left, right) = body.span(image, y);
        let rgb = if has("AugCombat") {
            [1.0, 0.35, 0.1]
        } else {
            [1.0, 0.7, 0.2]
        };
        glow(image, left + 5.0, y, 16.0, rgb, 0.8 * pulse);
        glow(image, right - 5.0, y, 16.0, rgb, 0.8 * pulse);
    }
    if has("AugPower") {
        glow(
            image,
            body.centre_x,
            body.at(0.30),
            14.0,
            [1.0, 0.9, 0.2],
            0.8 * pulse,
        );
    }
    if has("AugHeartLung") {
        glow(
            image,
            body.centre_x - 6.0,
            body.at(0.29),
            10.0,
            [1.0, 0.2, 0.3],
            pulse,
        );
    }
    if has("AugDrone") {
        let angle = time * 2.2;
        let (x, y) = (
            body.centre_x + angle.cos() * 44.0,
            head_y - 12.0 + angle.sin() * 9.0,
        );
        glow(image, x, y, 7.0, [0.4, 0.9, 1.0], 1.0);
    }
}

/// Thin bright line with a soft halo, stamped pixel by pixel.
fn stroke(image: &mut ColorImage, a: (f32, f32), b: (f32, f32), strength: f32) {
    let length = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt().max(1.0);
    let steps = (length * 1.5) as usize;
    for i in 0..=steps {
        let t = i as f32 / steps.max(1) as f32;
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        glow(image, x, y, 3.2, [0.3, 0.6, 1.0], 0.5 * strength);
        glow(image, x, y, 1.3, [0.9, 0.97, 1.0], strength);
    }
}

/// Jagged path leaving the ball: short hops with sharp sideways kicks.
fn bolt(
    image: &mut ColorImage,
    from: (f32, f32),
    angle: f32,
    length: f32,
    hops: u32,
    seed: u32,
    hash: &dyn Fn(u32) -> f32,
) -> Vec<(f32, f32)> {
    let hop = length / hops as f32;
    let (dx, dy) = (angle.cos(), angle.sin());
    let (px, py) = (-dy, dx);
    let mut points = vec![from];
    let mut at = from;
    for i in 0..hops {
        let kick = (hash(seed + i) - 0.5) * hop * 2.2;
        at = (at.0 + dx * hop + px * kick, at.1 + dy * hop + py * kick);
        let fade = 1.0 - i as f32 / hops as f32 * 0.6;
        stroke(image, *points.last().unwrap(), at, fade);
        points.push(at);
    }
    points
}

/// Lightning from the logo's centre ball at `(cx, cy)` with pixel `radius`.
/// Bolts re-roll about fifteen times a second and not every slot fires, so it
/// crackles instead of waving.
pub(crate) fn electricity(image: &mut ColorImage, time: f32, ball: (f32, f32, f32)) {
    let (cx, cy, radius) = ball;
    let tick = (time * 15.0) as u32;
    let hash = move |n: u32| {
        let mut v = n
            .wrapping_add(tick.wrapping_mul(0x27d4_eb2f))
            .wrapping_mul(0x9e37_79b1)
            ^ 0x85eb_ca6b;
        v ^= v >> 15;
        v = v.wrapping_mul(0x2c1b_3c6d);
        (v ^ (v >> 12)) as f32 / u32::MAX as f32
    };
    glow(
        image,
        cx,
        cy,
        radius * 1.9,
        [0.3, 0.6, 1.0],
        0.5 + 0.3 * hash(1),
    );
    glow(image, cx, cy, radius * 0.8, [0.85, 0.95, 1.0], 0.5);
    for slot in 0..4u32 {
        if hash(100 + slot) < 0.35 {
            continue;
        }
        let angle = (slot as f32 / 4.0 + hash(200 + slot) * 0.2) * std::f32::consts::TAU;
        let from = (
            cx + angle.cos() * radius * 0.9,
            cy + angle.sin() * radius * 0.9,
        );
        let path = bolt(
            image,
            from,
            angle,
            radius * (2.6 + 1.6 * hash(300 + slot)),
            6,
            400 + slot * 20,
            &hash,
        );
        // One fork off the middle of the path.
        if let Some(&start) = path.get(3) {
            let fork = angle + (hash(500 + slot) - 0.5) * 1.6;
            bolt(image, start, fork, radius * 0.9, 3, 600 + slot * 20, &hash);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn figure() -> ColorImage {
        let mut image = ColorImage::new([80, 120], Color32::TRANSPARENT);
        for y in 10..110 {
            for x in 30..50 {
                image.pixels[y * 80 + x] = Color32::from_rgba_premultiplied(200, 200, 200, 255);
            }
        }
        image
    }

    #[test]
    fn idle_augmentations_change_nothing() {
        let mut image = figure();
        let before = image.pixels.clone();
        apply(&mut image, &["AugIFF", "AugDatalink"], 0.0);
        assert_eq!(before, image.pixels);
    }

    #[test]
    fn every_visible_effect_runs_without_panicking_and_paints() {
        for class in VISIBLE {
            let mut image = figure();
            let before = image.pixels.clone();
            apply(&mut image, &[class], 0.4);
            assert_ne!(before, image.pixels, "{class} drew nothing");
        }
    }

    #[test]
    fn electricity_paints_blue_at_the_centre() {
        let mut image = ColorImage::new([120, 80], Color32::TRANSPARENT);
        electricity(&mut image, 0.3, (60.0, 36.0, 8.0));
        assert!(image.pixels[36 * 120 + 60].b() > 100);
    }

    #[test]
    fn an_empty_frame_is_left_alone() {
        let mut image = ColorImage::new([40, 40], Color32::TRANSPARENT);
        apply(&mut image, &["AugCloak", "AugShield"], 1.0);
        assert!(image.pixels.iter().all(|p| p.a() == 0));
    }
}
