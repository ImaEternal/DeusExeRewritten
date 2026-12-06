//! Engines the game can run on. "original" is the stock executable (or Deus
//! Exe); the others are open-source reimplementations the launcher can fetch
//! from GitHub, keep up to date and remove again.

use crate::*;

pub(crate) const ORIGINAL: &str = "original";

pub(crate) struct EngineDef {
    pub id: &'static str,
    pub name: &'static str,
    pub repo: &'static str,
    pub license: &'static str,
    pub blurb: &'static str,
    /// Where it stands, as its own authors describe it.
    pub status: &'static str,
    pub prerelease: bool,
    pub exe: &'static str,
    pub asset_ok: fn(&str) -> bool,
    /// Arguments that point the engine at the game folder.
    pub args: fn(&Path) -> Vec<String>,
    /// Environment variable the engine reads for the game folder, if any.
    pub env: Option<&'static str>,
}

fn lower(name: &str) -> String {
    name.to_ascii_lowercase()
}

fn path_arg(root: &Path) -> String {
    root.display().to_string()
}

pub(crate) const ENGINES: &[EngineDef] = &[
    EngineDef {
        id: "dxengine",
        name: "DXEngine",
        repo: "JuggyMcNutty/DXEngine",
        license: "see its licence file",
        blurb: "A hard fork of Surreal Engine made to play Deus Ex as the original does. Vulkan, OpenGL or software drawing, gamepad support.",
        status: "playable; not yet played through end to end",
        prerelease: false,
        exe: "DXEngine.exe",
        asset_ok: |n| lower(n) == "dxengine-windows-x86_64.zip",
        // No `--no-launcher`: that flag hides the engine's error window, which
        // turned every start-up failure into a silent exit.
        args: |root| vec![path_arg(root)],
        env: None,
    },
    EngineDef {
        id: "dxrust",
        name: "DX RUST",
        repo: "Grissyelda/dx-rust",
        license: "GPL-3.0",
        blurb: "A ground-up rewrite of Deus Ex in Rust and Bevy. Reads your game files, runs without the old engine.",
        status: "pre-release builds",
        prerelease: true,
        exe: "dxview.exe",
        asset_ok: |n| {
            let n = lower(n);
            n.starts_with("dxrust") && n.ends_with("windows.zip")
        },
        args: |root| vec!["--game".into(), path_arg(root)],
        env: None,
    },
    EngineDef {
        id: "surreal",
        name: "Surreal Engine",
        repo: "dpjudas/SurrealEngine",
        license: "see its licence file",
        blurb: "A general Unreal Engine 1 reimplementation (Unreal, Unreal Tournament, Deus Ex). The base DXEngine was forked from.",
        status: "nightly builds; Deus Ex support varies",
        prerelease: false,
        exe: "SurrealEngine.exe",
        asset_ok: |n| lower(n) == "surrealengine-windows-prerelease.zip",
        args: |root| vec![path_arg(root)],
        env: None,
    },
    EngineDef {
        id: "opende",
        name: "OpenDE",
        repo: "jarmitage99/OpenDE",
        license: "MIT",
        blurb: "An open-source Deus Ex engine and UnrealEd for Linux, Windows, macOS and the browser.",
        status: "tagged releases",
        prerelease: false,
        exe: "deusex.exe",
        asset_ok: |n| {
            let n = lower(n);
            n.starts_with("deusex-windows") && n.ends_with(".zip")
        },
        args: |_| Vec::new(),
        env: Some("DEUSEX_GAME_DATA"),
    },
];

pub(crate) fn def(id: &str) -> Option<&'static EngineDef> {
    ENGINES.iter().find(|e| e.id == id)
}

/// Display name for an engine id, "Original" included.
pub(crate) fn display_name(id: &str) -> &'static str {
    if id == ORIGINAL {
        "Original (stock or Deus Exe)"
    } else {
        def(id).map_or("Unknown", |d| d.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_safe() {
        for (i, e) in ENGINES.iter().enumerate() {
            assert!(engine_store::valid_id(e.id));
            assert!(deusexe_modkit::github::valid_repo(e.repo), "{}", e.repo);
            assert!(ENGINES.iter().skip(i + 1).all(|o| o.id != e.id));
            assert_ne!(e.id, ORIGINAL);
        }
    }

    #[test]
    fn asset_filters_pick_the_windows_build_only() {
        let dxe = def("dxengine").unwrap().asset_ok;
        assert!(dxe("DXEngine-windows-x86_64.zip"));
        assert!(!dxe("DXEngine-linux-x86_64.tar.gz") && !dxe("DXEngine-xbox360.zip"));
        let rust = def("dxrust").unwrap().asset_ok;
        assert!(rust("dxrust-14-windows.zip") && !rust("dxrust-14-android.apk"));
        let ode = def("opende").unwrap().asset_ok;
        assert!(ode("deusex-windows-1.0.5.zip") && !ode("deusex-1.0.5.flatpak"));
    }

    #[test]
    #[ignore = "downloads every engine from GitHub"]
    fn live_every_engine_installs_and_uninstalls() {
        let root =
            std::env::temp_dir().join(format!("deusexe-engines-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for def in ENGINES {
            let got = engine_store::install_latest(
                &root,
                def.id,
                def.repo,
                def.prerelease,
                &def.asset_ok,
                def.exe,
                |_, _| {},
            );
            match got {
                Ok(i) => {
                    println!(
                        "ENGINE {} {} -> {}",
                        def.id,
                        i.tag,
                        i.exe.strip_prefix(&root).unwrap().display()
                    );
                    assert_eq!(engine_store::installed(&root, def.id), Some(i));
                    engine_store::uninstall(&root, def.id).unwrap();
                    assert!(engine_store::installed(&root, def.id).is_none());
                }
                Err(error) => println!("ENGINE {} FAILED {error}", def.id),
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
