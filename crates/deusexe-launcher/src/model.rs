//! Real Deus Ex DXLogo mesh (exported from DeusExDeco) with a small software
//! rasterizer, so the launcher shows an actual game asset in 3D.

use std::collections::HashMap;

use egui::{Color32, ColorImage};
use serde::Deserialize;

#[derive(Deserialize)]
struct Geometry {
    textures: HashMap<String, TextureInfo>,
    parts: Vec<Part>,
}

#[derive(Deserialize)]
struct TextureInfo {
    file: String,
}

#[derive(Deserialize)]
struct Part {
    texture: String,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
}

pub struct Mesh {
    vertices: Vec<Vertex>,
    triangles: Vec<[u32; 3]>,
    texture: Vec<[u8; 4]>,
    tex_width: usize,
    tex_height: usize,
    center: [f32; 3],
    scale: f32,
}

impl Mesh {
    pub fn from_json(json: &str) -> Self {
        Self::parse(json, None)
    }

    pub fn from_json_with_texture(json: &str, texture: &[u8]) -> Self {
        Self::parse(json, Some(texture))
    }

    fn parse(json: &str, texture_override: Option<&[u8]>) -> Self {
        let geometry: Geometry = serde_json::from_str(json).expect("mesh geometry");
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        let mut texture_name = None;

        for part in geometry.parts {
            let base = vertices.len() as u32;
            if texture_name.is_none() {
                texture_name = Some(part.texture.clone());
            }
            for i in 0..part.positions.len() {
                vertices.push(Vertex {
                    position: part.positions[i],
                    normal: part.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]),
                    uv: part.uvs.get(i).copied().unwrap_or([0.0, 0.0]),
                });
            }
            for chunk in part.indices.chunks_exact(3) {
                let triangle = [chunk[0] + base, chunk[1] + base, chunk[2] + base];
                if triangle.iter().all(|i| (*i as usize) < vertices.len()) {
                    triangles.push(triangle);
                }
            }
        }

        let texture_path = texture_name
            .as_ref()
            .and_then(|name| geometry.textures.get(name))
            .map(|info| info.file.as_str())
            .unwrap_or("");
        let texture_bytes = texture_override.unwrap_or_else(|| match texture_path {
            path if path.contains("DXLogoTex1") => {
                include_bytes!("../assets/dxlogo/DeusExDeco_Skins_DXLogoTex1.png").as_slice()
            }
            _ => include_bytes!("../assets/icon.png").as_slice(),
        });
        let image = image::load_from_memory(texture_bytes)
            .expect("logo texture")
            .to_rgba8();
        let (tex_width, tex_height) = image.dimensions();
        let texture = image.pixels().map(|p| p.0).collect::<Vec<[u8; 4]>>();

        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for vertex in &vertices {
            for axis in 0..3 {
                min[axis] = min[axis].min(vertex.position[axis]);
                max[axis] = max[axis].max(vertex.position[axis]);
            }
        }
        let center = [
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
            (min[2] + max[2]) * 0.5,
        ];
        let extent = (0..3)
            .map(|axis| max[axis] - min[axis])
            .fold(0.0f32, f32::max)
            .max(0.001);

        Self {
            vertices,
            triangles,
            texture,
            tex_width: tex_width as usize,
            tex_height: tex_height as usize,
            center,
            scale: 5.6 / extent,
        }
    }

    pub fn render(&self, angle: f32, width: usize, height: usize) -> ColorImage {
        self.render_internal(angle, width, height, true)
    }

    pub fn render_chrome(&self, angle: f32, width: usize, height: usize) -> ColorImage {
        self.render_internal(angle, width, height, false)
    }

    fn render_internal(
        &self,
        angle: f32,
        width: usize,
        height: usize,
        textured: bool,
    ) -> ColorImage {
        let mut pixels = vec![Color32::TRANSPARENT; width * height];
        let mut depth = vec![f32::INFINITY; width * height];
        let (sin_y, cos_y) = angle.sin_cos();

        let rotate = |position: [f32; 3], normal: [f32; 3]| {
            let p = [
                (position[0] - self.center[0]) * self.scale,
                (position[1] - self.center[1]) * self.scale,
                (position[2] - self.center[2]) * self.scale,
            ];
            // The Unreal logo lies in the X-Z plane; face it toward the camera.
            let p = [p[0], p[2], -p[1]];
            let p = [
                p[0] * cos_y + p[2] * sin_y,
                p[1],
                -p[0] * sin_y + p[2] * cos_y,
            ];
            let n0 = [normal[0], normal[2], -normal[1]];
            let n = [
                n0[0] * cos_y + n0[2] * sin_y,
                n0[1],
                -n0[0] * sin_y + n0[2] * cos_y,
            ];
            (p, n)
        };

        let focal = height as f32 * 0.95;
        let camera = 7.5;
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.46;

        for triangle in &self.triangles {
            let mut screen = [(0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32); 3];
            let mut normal = [0.0f32; 3];
            for (slot, index) in triangle.iter().enumerate() {
                let vertex = &self.vertices[*index as usize];
                let (p, n) = rotate(vertex.position, vertex.normal);
                normal[0] += n[0];
                normal[1] += n[1];
                normal[2] += n[2];
                let z = p[2] + camera;
                if z <= 0.1 {
                    screen[slot].2 = -1.0;
                    continue;
                }
                screen[slot] = (
                    cx + p[0] * focal / z,
                    cy - p[1] * focal / z,
                    1.0 / z,
                    vertex.uv[0],
                    vertex.uv[1],
                );
            }
            if screen.iter().any(|v| v.2 < 0.0) {
                continue;
            }

            let area = (screen[1].0 - screen[0].0) * (screen[2].1 - screen[0].1)
                - (screen[2].0 - screen[0].0) * (screen[1].1 - screen[0].1);
            if area.abs() < 0.001 {
                continue;
            }

            let length =
                (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
            if length > 0.0 {
                normal = [normal[0] / length, normal[1] / length, normal[2] / length];
            }
            let key = (normal[2].abs() * 0.75 + normal[0].abs() * 0.25).clamp(0.0, 1.0);
            let light = 0.22 + 0.78 * key;
            let tint = [0.88f32, 0.96, 1.08];

            let min_x = screen
                .iter()
                .map(|v| v.0)
                .fold(f32::INFINITY, f32::min)
                .floor()
                .max(0.0) as usize;
            let max_x = screen
                .iter()
                .map(|v| v.0)
                .fold(f32::NEG_INFINITY, f32::max)
                .ceil()
                .min(width as f32) as usize;
            let min_y = screen
                .iter()
                .map(|v| v.1)
                .fold(f32::INFINITY, f32::min)
                .floor()
                .max(0.0) as usize;
            let max_y = screen
                .iter()
                .map(|v| v.1)
                .fold(f32::NEG_INFINITY, f32::max)
                .ceil()
                .min(height as f32) as usize;

            for y in min_y..max_y {
                for x in min_x..max_x {
                    let px = x as f32 + 0.5;
                    let py = y as f32 + 0.5;
                    let w0 = ((screen[1].0 - px) * (screen[2].1 - py)
                        - (screen[2].0 - px) * (screen[1].1 - py))
                        / area;
                    let w1 = ((screen[2].0 - px) * (screen[0].1 - py)
                        - (screen[0].0 - px) * (screen[2].1 - py))
                        / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let inv_z = w0 * screen[0].2 + w1 * screen[1].2 + w2 * screen[2].2;
                    if inv_z <= 0.0 {
                        continue;
                    }
                    let z = 1.0 / inv_z;
                    let index = y * width + x;
                    if z >= depth[index] {
                        continue;
                    }
                    let u = w0 * screen[0].3 + w1 * screen[1].3 + w2 * screen[2].3;
                    let v = w0 * screen[0].4 + w1 * screen[1].4 + w2 * screen[2].4;
                    let tex_x =
                        (u.rem_euclid(1.0) * self.tex_width as f32) as usize % self.tex_width;
                    let tex_y = ((1.0 - v.rem_euclid(1.0)) * self.tex_height as f32) as usize
                        % self.tex_height;
                    let (r, g, b, alpha) = if textured {
                        let texel = self.texture[tex_y * self.tex_width + tex_x];
                        if texel[3] < 8 {
                            continue;
                        }
                        let specular = normal[2].abs().powf(24.0) * 0.75;
                        let rim = (1.0 - normal[2].abs()).powf(3.0) * 0.28;
                        (
                            (texel[0] as f32 * light * tint[0] + 255.0 * specular + 80.0 * rim)
                                .min(255.0) as u8,
                            (texel[1] as f32 * light * tint[1] + 255.0 * specular + 95.0 * rim)
                                .min(255.0) as u8,
                            (texel[2] as f32 * light * tint[2] + 255.0 * specular + 115.0 * rim)
                                .min(255.0) as u8,
                            texel[3],
                        )
                    } else {
                        // Reflective chrome: cool base, strong highlight toward the camera.
                        let facing = normal[2].abs();
                        let spec = facing.powf(10.0);
                        let shade = 0.16 + 0.42 * facing + 0.9 * spec;
                        let reflection = (normal[1] * 0.5 + 0.5) * 0.25;
                        (
                            (74.0 + 181.0 * shade + 60.0 * reflection).min(255.0) as u8,
                            (86.0 + 169.0 * shade + 55.0 * reflection).min(255.0) as u8,
                            (96.0 + 159.0 * shade + 40.0 * reflection).min(255.0) as u8,
                            255,
                        )
                    };
                    depth[index] = z;
                    pixels[index] = Color32::from_rgba_premultiplied(r, g, b, alpha);
                }
            }
        }

        ColorImage {
            size: [width, height],
            pixels,
        }
    }
    pub fn render_wireframe(&self, angle: f32, width: usize, height: usize) -> ColorImage {
        let mut pixels = vec![Color32::TRANSPARENT; width * height];
        let mut depth = vec![f32::INFINITY; width * height];
        let (sin_y, cos_y) = angle.sin_cos();
        let rotate = |position: [f32; 3]| {
            let p = [
                (position[0] - self.center[0]) * self.scale,
                (position[1] - self.center[1]) * self.scale,
                (position[2] - self.center[2]) * self.scale,
            ];
            let p = [p[0], p[2], -p[1]];
            [
                p[0] * cos_y + p[2] * sin_y,
                p[1],
                -p[0] * sin_y + p[2] * cos_y,
            ]
        };
        let focal = height as f32 * 0.95;
        let camera = 7.5;
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.46;

        for triangle in &self.triangles {
            let mut screen = [(0.0f32, 0.0f32, 0.0f32); 3];
            let mut skip = false;
            for (slot, index) in triangle.iter().enumerate() {
                let p = rotate(self.vertices[*index as usize].position);
                let z = p[2] + camera;
                if z <= 0.1 {
                    skip = true;
                    break;
                }
                screen[slot] = (cx + p[0] * focal / z, cy - p[1] * focal / z, 1.0 / z);
            }
            if skip {
                continue;
            }
            for edge in [(0, 1), (1, 2), (2, 0)] {
                line(
                    screen[edge.0],
                    screen[edge.1],
                    &mut pixels,
                    &mut depth,
                    width,
                    height,
                );
            }
        }
        ColorImage {
            size: [width, height],
            pixels,
        }
    }
}

fn line(
    a: (f32, f32, f32),
    b: (f32, f32, f32),
    pixels: &mut [Color32],
    depth: &mut [f32],
    width: usize,
    height: usize,
) {
    let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs())).ceil() as usize;
    let steps = steps.max(1);
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let x = a.0 + (b.0 - a.0) * t;
        let y = a.1 + (b.1 - a.1) * t;
        let inv_z = a.2 + (b.2 - a.2) * t;
        if inv_z <= 0.0 || x < 0.0 || y < 0.0 {
            continue;
        }
        let (x, y) = (x as usize, y as usize);
        if x >= width || y >= height {
            continue;
        }
        let z = 1.0 / inv_z;
        let index = y * width + x;
        if z > depth[index] {
            continue;
        }
        depth[index] = z;
        let glow = (1.0 - (z / 12.0)).clamp(0.35, 1.0);
        pixels[index] =
            Color32::from_rgba_premultiplied((40.0 * glow) as u8, (170.0 * glow) as u8, 255, 255);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_the_logo_visible() {
        let mesh = Mesh::from_json(include_str!("../assets/dxlogo/geometry.json"));
        let image = mesh.render(0.0, 460, 230);
        let visible = image.pixels.iter().filter(|p| p.a() > 0).count();
        let mut rgba = Vec::with_capacity(460 * 230 * 4);
        for pixel in &image.pixels {
            rgba.extend_from_slice(&[pixel.r(), pixel.g(), pixel.b(), 255]);
        }
        let _ = image::save_buffer(
            "/tmp/opencode/logo-render.png",
            &rgba,
            460,
            230,
            image::ColorType::Rgba8,
        );
        println!("visible pixels: {visible}");
        assert!(visible > 5000, "logo should cover a meaningful area");
    }
}

#[cfg(test)]
mod player_tests {
    use super::*;

    #[test]
    fn renders_player_mesh() {
        let mesh = Mesh::from_json_with_texture(
            include_str!("../assets/player/male.json"),
            include_bytes!("../assets/player/male_atlas.png"),
        );
        let image = mesh.render(std::f32::consts::PI, 300, 420);
        let visible = image.pixels.iter().filter(|p| p.a() > 0).count();
        let mut rgba = Vec::with_capacity(300 * 420 * 4);
        for pixel in &image.pixels {
            rgba.extend_from_slice(&[pixel.r(), pixel.g(), pixel.b(), 255]);
        }
        let path = std::env::temp_dir().join("deusexe-player-render.png");
        let _ = image::save_buffer(path, &rgba, 300, 420, image::ColorType::Rgba8);
        println!("player visible pixels: {visible}");
        assert!(visible > 5000);
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;

    fn save(image: &ColorImage, path: &str) {
        let mut rgba = Vec::with_capacity(image.size[0] * image.size[1] * 4);
        for p in &image.pixels {
            rgba.extend_from_slice(&[p.r(), p.g(), p.b(), p.a()]);
        }
        let _ = image::save_buffer(
            path,
            &rgba,
            image.size[0] as u32,
            image.size[1] as u32,
            image::ColorType::Rgba8,
        );
    }

    #[test]
    fn renders_blue_wireframe() {
        let mesh = Mesh::from_json_with_texture(
            include_str!("../assets/player/male.json"),
            include_bytes!("../assets/player/male_atlas.png"),
        );
        let image = mesh.render_wireframe(0.5, 280, 380);
        let blue = image
            .pixels
            .iter()
            .filter(|p| p.a() > 0 && p.b() > 200)
            .count();
        save(&image, "/tmp/opencode/wireframe.png");
        println!("wireframe blue pixels: {blue}");
        assert!(blue > 1000);
    }

    #[test]
    fn renders_chrome_logo() {
        let mesh = Mesh::from_json(include_str!("../assets/dxlogo/geometry.json"));
        let image = mesh.render_chrome(0.5, 340, 180);
        save(&image, "/tmp/opencode/chrome.png");
        assert!(image.pixels.iter().any(|p| p.a() > 0));
    }
}
