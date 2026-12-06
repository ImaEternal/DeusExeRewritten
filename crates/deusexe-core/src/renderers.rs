//! Renderers advertised by the game's `.int` files.

use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renderer {
    pub class: String,
    pub caption: String,
}

/// Which DirectX (or other) generation a renderer class belongs to.
pub fn api_label(class: &str) -> &'static str {
    let c = class.to_ascii_lowercase();
    if c.starts_with("d3d12") {
        "DX12"
    } else if c.starts_with("d3d11") {
        "DX11"
    } else if c.starts_with("d3d10") {
        "DX10"
    } else if c.starts_with("d3d9") {
        "DX9"
    } else if c.starts_with("d3ddrv") || c.starts_with("d3d8") {
        "DX7"
    } else if c.starts_with("opengl") {
        "OpenGL"
    } else if c.starts_with("glide") {
        "Glide"
    } else if c.starts_with("softdrv") {
        "Software"
    } else {
        ""
    }
}

pub fn discover(system_dir: &Path) -> Vec<Renderer> {
    let mut classes = BTreeMap::<String, String>::new();
    let Ok(entries) = std::fs::read_dir(system_dir) else {
        return fallback();
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("int"))
        {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        for line in text.lines() {
            if line.contains("MetaClass=Engine.RenderDevice")
                && let Some(class) = between(line, "Name=", ',')
            {
                classes.entry(class.to_owned()).or_default();
            }
            if line.contains("Preferences=") && line.contains("Class=") {
                let Some(class) = between(line, "Class=", ',') else {
                    continue;
                };
                let Some(caption) = quoted(line, "Caption=") else {
                    continue;
                };
                if let Some(current) = classes.get_mut(class)
                    && current.is_empty()
                {
                    *current = caption.to_owned();
                }
            }
        }
    }

    if classes.is_empty() {
        return fallback();
    }
    let mut renderers: Vec<Renderer> = classes
        .into_iter()
        .map(|(class, caption)| Renderer {
            caption: if caption.is_empty() {
                class.clone()
            } else {
                caption
            },
            class,
        })
        .collect();
    renderers.sort_by_key(|a| a.caption.to_lowercase());
    renderers
}

fn between<'a>(line: &'a str, key: &str, end: char) -> Option<&'a str> {
    let start = line.find(key)? + key.len();
    let rest = &line[start..];
    let stop = rest.find([end, ')']).unwrap_or(rest.len());
    let value = rest[..stop].trim();
    (!value.is_empty()).then_some(value)
}

fn quoted<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let start = line.find(key)? + key.len();
    let rest = &line[start..];
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn fallback() -> Vec<Renderer> {
    [
        ("D3DDrv.D3DRenderDevice", "Direct3D Support"),
        ("OpenGLDrv.OpenGLRenderDevice", "OpenGL Support"),
        ("SoftDrv.SoftwareRenderDevice", "Software Rendering"),
        ("GlideDrv.GlideRenderDevice", "3dfx Glide Support"),
    ]
    .into_iter()
    .map(|(class, caption)| Renderer {
        class: class.to_owned(),
        caption: caption.to_owned(),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("deusexe-renderers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn discovers_renderers_and_captions() {
        let dir = temp("int");
        std::fs::write(
            dir.join("D3DDrv.int"),
            "Object=(Name=D3DDrv.D3DRenderDevice,Class=Class,MetaClass=Engine.RenderDevice,Autodetect=)\n\
             Preferences=(Caption=\"Direct3D support\",Parent=\"Rendering\",Class=D3DDrv.D3DRenderDevice,Immediate=True)\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("SoftDrv.int"),
            "Object=(Name=SoftDrv.SoftwareRenderDevice,Class=Class,MetaClass=Engine.RenderDevice,Autodetect=)\n",
        )
        .unwrap();
        std::fs::write(dir.join("Other.int"), "Object=(Name=Foo.Bar,Class=Class)\n").unwrap();

        let found = discover(&dir);
        assert_eq!(
            found,
            vec![
                Renderer {
                    class: "D3DDrv.D3DRenderDevice".into(),
                    caption: "Direct3D support".into()
                },
                Renderer {
                    class: "SoftDrv.SoftwareRenderDevice".into(),
                    caption: "SoftDrv.SoftwareRenderDevice".into()
                },
            ]
        );
    }

    #[test]
    fn classes_map_to_a_directx_generation() {
        assert_eq!(api_label("D3D10Drv.D3D10RenderDevice"), "DX10");
        assert_eq!(api_label("D3D9Drv.D3D9RenderDevice"), "DX9");
        assert_eq!(api_label("D3DDrv.D3DRenderDevice"), "DX7");
        assert_eq!(api_label("OpenGLDrv.OpenGLRenderDevice"), "OpenGL");
        assert_eq!(api_label("Foo.Bar"), "");
    }

    #[test]
    fn falls_back_when_no_int_files_exist() {
        let dir = temp("empty");
        assert_eq!(discover(&dir).len(), 4);
    }
}
