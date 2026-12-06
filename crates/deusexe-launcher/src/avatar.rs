//! Player preview that decodes its mesh and atlas on first use, so a launcher
//! that never opens the Profile tab never pays for them.

use std::cell::OnceCell;

use crate::*;

/// One gender of the Profile preview.
pub(crate) struct Avatar {
    name: &'static str,
    json: &'static str,
    atlas: &'static [u8],
    mesh: OnceCell<Mesh>,
    texture: Option<TextureHandle>,
}

impl Avatar {
    pub(crate) fn new(name: &'static str, json: &'static str, atlas: &'static [u8]) -> Self {
        Self {
            name,
            json,
            atlas,
            mesh: OnceCell::new(),
            texture: None,
        }
    }

    pub(crate) fn texture(&self) -> Option<&TextureHandle> {
        self.texture.as_ref()
    }

    /// Rasterizes one frame; `skinned` false draws the wireframe fallback.
    pub(crate) fn render(
        &mut self,
        ctx: &egui::Context,
        angle: f32,
        skinned: bool,
        size: [usize; 2],
        active_augs: &[&str],
        time: f32,
    ) {
        let mesh = self
            .mesh
            .get_or_init(|| Mesh::from_json_with_texture(self.json, self.atlas));
        let mut image = if skinned {
            mesh.render(angle, size[0], size[1])
        } else {
            mesh.render_wireframe(angle, size[0], size[1])
        };
        fx::apply(&mut image, active_augs, time);
        match &mut self.texture {
            Some(texture) => texture.set(image, TextureOptions::LINEAR),
            None => {
                self.texture = Some(ctx.load_texture(self.name, image, TextureOptions::LINEAR));
            }
        }
    }
}
