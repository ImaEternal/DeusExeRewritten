//! Preview switches for checking the UI without a screen grabber. Compiled
//! only with `--features devtools`; release builds carry none of it.

use crate::*;

#[cfg(feature = "devtools")]
pub(crate) fn demo_launch(ctx: &egui::Context) -> bool {
    std::env::var_os("DEUSEXE_DEMO_LAUNCH").is_some() && ctx.cumulative_pass_nr() == 5
}

/// `DEUSEXE_DEMO_AUGS=AugCloak,AugShield` stands in for a save's augmentations.
#[cfg(feature = "devtools")]
pub(crate) fn demo_augs() -> Option<Vec<String>> {
    let demo = std::env::var("DEUSEXE_DEMO_AUGS").ok()?;
    Some(demo.split(',').map(|s| s.trim().to_owned()).collect())
}

/// `DEUSEXE_SCREENSHOT=<file.png>` saves the window after a short settle and
/// exits; used to check the layout without a screen grabber.
#[cfg(feature = "devtools")]
pub(crate) fn capture_if_asked(ctx: &egui::Context) {
    let Some(path) = std::env::var_os("DEUSEXE_SCREENSHOT") else {
        return;
    };
    ctx.request_repaint();
    let at = std::env::var("DEUSEXE_SHOT_FRAME")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(90);
    if ctx.cumulative_pass_nr() == at {
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
    }
    let shot = ctx.input(|i| {
        i.events.iter().find_map(|event| match event {
            egui::Event::Screenshot { image, .. } => Some(image.clone()),
            _ => None,
        })
    });
    if let Some(image) = shot {
        let [w, h] = image.size;
        let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
        if let Some(buffer) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
            let _ = buffer.save(path);
        }
        std::process::exit(0);
    }
}

#[cfg(not(feature = "devtools"))]
pub(crate) fn demo_launch(_: &egui::Context) -> bool {
    false
}

#[cfg(not(feature = "devtools"))]
pub(crate) fn demo_augs() -> Option<Vec<String>> {
    None
}

#[cfg(not(feature = "devtools"))]
pub(crate) fn capture_if_asked(_: &egui::Context) {}
