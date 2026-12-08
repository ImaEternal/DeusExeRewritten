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
    /// Installed into the game's System folder (reversibly) instead of the
    /// launcher's own folder.
    pub in_system: bool,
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
        in_system: false,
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
        in_system: false,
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
        in_system: false,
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
        in_system: false,
    },
];

/// CPU type from a PE file's header: 0x8664 is 64-bit, 0x014c is 32-bit.
fn pe_machine(path: &Path) -> Option<u16> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 64];
    file.read_exact(&mut head).ok()?;
    if &head[..2] != b"MZ" {
        return None;
    }
    let at = u32::from_le_bytes(head[60..64].try_into().ok()?) as u64;
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut pe = [0u8; 6];
    file.read_exact(&mut pe).ok()?;
    (&pe[..4] == b"PE\0\0").then(|| u16::from_le_bytes([pe[4], pe[5]]))
}

/// Names of the DLLs a PE file imports, read from its import table.
fn pe_imports(path: &Path) -> Vec<String> {
    let Ok(data) = std::fs::read(path) else {
        return Vec::new();
    };
    let u16_at = |o: usize| {
        data.get(o..o + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
    };
    let u32_at = |o: usize| {
        data.get(o..o + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    let Some(pe) = u32_at(60) else {
        return Vec::new();
    };
    let Some(sections) = u16_at(pe + 6) else {
        return Vec::new();
    };
    let Some(opt_size) = u16_at(pe + 20) else {
        return Vec::new();
    };
    let opt = pe + 24;
    let dir = match u16_at(opt) {
        Some(0x20b) => opt + 120,
        Some(0x10b) => opt + 104,
        _ => return Vec::new(),
    };
    let Some(import_rva) = u32_at(dir) else {
        return Vec::new();
    };
    let table = opt + opt_size;
    let to_offset = |rva: usize| {
        (0..sections).find_map(|i| {
            let s = table + i * 40;
            let (virt, size, raw) = (
                u32_at(s + 12)?,
                u32_at(s + 16)?.max(u32_at(s + 8)?),
                u32_at(s + 20)?,
            );
            (rva >= virt && rva < virt + size).then(|| rva - virt + raw)
        })
    };
    let Some(mut at) = to_offset(import_rva) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    while let (Some(name_rva), Some(next)) = (u32_at(at + 12), Some(at + 20)) {
        if name_rva == 0 || names.len() > 256 {
            break;
        }
        if let Some(start) = to_offset(name_rva) {
            let bytes: Vec<u8> = data[start..]
                .iter()
                .take_while(|b| **b != 0)
                .copied()
                .collect();
            names.push(String::from_utf8_lossy(&bytes).into_owned());
        }
        at = next;
    }
    names
}

/// Where Windows would find `dll` for a program in `exe_dir`: its own folder,
/// then the system folders, then the working folder and PATH.
fn resolve_dll(dll: &str, exe_dir: &Path, cwd: &Path, path_var: &str) -> Option<PathBuf> {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from);
    let mut dirs = vec![exe_dir.to_path_buf()];
    if let Some(root) = &root {
        if cfg!(all(windows, target_pointer_width = "32")) {
            let sysnative = root.join("Sysnative");
            if sysnative.is_dir() {
                dirs.push(sysnative);
            }
        }
        dirs.push(root.join("System32"));
        dirs.push(root.clone());
    }
    dirs.push(cwd.to_path_buf());
    dirs.extend(std::env::split_paths(path_var));
    dirs.into_iter().map(|d| d.join(dll)).find(|p| p.is_file())
}

/// The DLLs the engine would load that are the wrong kind, found by walking
/// its import table the way Windows resolves it. Only meaningful on Windows.
fn bad_imports(exe: &Path, cwd: &Path) -> Vec<String> {
    let Some(dir) = exe.parent() else {
        return Vec::new();
    };
    let path_var = std::env::var("PATH").unwrap_or_default();
    let mut issues = Vec::new();
    for dll in pe_imports(exe) {
        if dll.to_ascii_lowercase().starts_with("api-ms-win-") {
            continue;
        }
        if let Some(found) = resolve_dll(&dll, dir, cwd, &path_var)
            && let Some(machine) = pe_machine(&found)
            && machine != 0x8664
        {
            issues.push(format!(
                "{dll} would be loaded from {} and is 32-bit",
                found.display()
            ));
        }
    }
    issues
}

/// Problems that would stop `exe` from starting: a missing file, or a program
/// or DLL beside it that is not 64-bit (Windows reports that as 0xC000007B).
pub(crate) fn diagnose(exe: &Path, own: Option<&[String]>) -> Vec<String> {
    let mut issues = Vec::new();
    if !exe.is_file() {
        return vec![format!(
            "{} is missing; reinstall the engine",
            exe.display()
        )];
    }
    let Some(dir) = exe.parent() else {
        return issues;
    };
    let files = std::iter::once(exe.to_path_buf()).chain(
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("dll")))
            // Beside the game's own files, only the engine's DLLs are its business.
            .filter(|p| {
                own.is_none_or(|own| {
                    let name = p
                        .file_name()
                        .map(|n| n.to_string_lossy().to_ascii_lowercase());
                    own.iter().any(|f| Some(f.to_ascii_lowercase()) == name)
                })
            }),
    );
    for file in files {
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match pe_machine(&file) {
            Some(0x8664) => {}
            Some(0x014c) => issues.push(format!(
                "{name} is 32-bit but the engine is 64-bit; reinstall the engine"
            )),
            Some(_) => issues.push(format!("{name} is built for a different CPU")),
            None => issues.push(format!(
                "{name} is damaged (not a program file); reinstall the engine"
            )),
        }
    }
    if cfg!(windows) {
        issues.extend(bad_imports(exe, dir));
    }
    issues
}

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
    fn diagnose_flags_missing_damaged_and_32_bit_files() {
        let dir = std::env::temp_dir().join(format!("deusexe-diag-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pe = |machine: u16| {
            let mut b = vec![0u8; 128];
            b[..2].copy_from_slice(b"MZ");
            b[60] = 64;
            b[64..68].copy_from_slice(b"PE\0\0");
            b[68..70].copy_from_slice(&machine.to_le_bytes());
            b
        };
        let exe = dir.join("E.exe");
        std::fs::write(&exe, pe(0x8664)).unwrap();
        assert!(diagnose(&exe, None).is_empty());
        std::fs::write(dir.join("a.dll"), pe(0x014c)).unwrap();
        std::fs::write(dir.join("b.dll"), b"junk").unwrap();
        let issues = diagnose(&exe, None);
        assert!(
            diagnose(&exe, Some(&["b.dll".to_owned()]))
                .iter()
                .all(|i| !i.starts_with("a.dll"))
        );
        assert!(issues.iter().any(|i| i.starts_with("a.dll is 32-bit")));
        assert!(issues.iter().any(|i| i.starts_with("b.dll is damaged")));
        assert!(!diagnose(&dir.join("nope.exe"), None).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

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
        let system = root.join("System");
        std::fs::create_dir_all(&system).unwrap();
        std::fs::write(system.join("DeusEx.exe"), b"game").unwrap();
        for def in ENGINES {
            let got = engine_store::install_latest(
                &root,
                def.id,
                def.repo,
                def.prerelease,
                &def.asset_ok,
                def.exe,
                def.in_system.then_some(system.as_path()),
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
                    assert_eq!(
                        engine_store::installed(&root, def.id, Some(&system)),
                        Some(i)
                    );
                    engine_store::uninstall(&root, def.id, Some(&system)).unwrap();
                    assert!(engine_store::installed(&root, def.id, Some(&system)).is_none());
                }
                Err(error) => println!("ENGINE {} FAILED {error}", def.id),
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore = "needs a Windows exe: set PE_SAMPLE"]
    fn reads_the_import_table_of_a_real_exe() {
        let path = std::env::var("PE_SAMPLE").unwrap();
        let imports = pe_imports(Path::new(&path));
        println!("IMPORTS {imports:?}");
        assert!(
            imports
                .iter()
                .any(|i| i.eq_ignore_ascii_case("kernel32.dll"))
        );
    }
}
