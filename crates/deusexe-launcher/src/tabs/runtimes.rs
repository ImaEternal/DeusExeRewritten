use crate::*;

/// A Microsoft runtime that some games and mods need. All are the 32-bit builds (Deus Ex is 32-bit), pinned by SHA-256.
pub(crate) struct Runtime {
    pub(crate) name: &'static str,
    pub(crate) needed_by: &'static str,
    #[cfg_attr(not(windows), allow(dead_code))]
    url: &'static str,
    #[cfg_attr(not(windows), allow(dead_code))]
    sha256: &'static str,
    #[cfg_attr(not(windows), allow(dead_code))]
    args: &'static str,
    /// A file this runtime puts in SysWOW64, used to tell whether it is there already ("" = cannot tell).
    #[cfg_attr(not(windows), allow(dead_code))]
    probe: &'static str,
}

pub(crate) const RUNTIMES: [Runtime; 6] = [
    Runtime {
        name: "Visual C++ 2008 SP1",
        needed_by: "The Nameless Mod's TNMNative (per its manual)",
        url: "https://download.microsoft.com/download/5/D/8/5D8C65CB-C849-4025-8E95-C3966CAFD8AE/vcredist_x86.exe",
        sha256: "8742bcbf24ef328a72d2a27b693cc7071e38d3bb4b9b44dec42aa3d2c8d61d92",
        args: "/q",
        probe: "",
    },
    Runtime {
        name: "Visual C++ 2010 SP1",
        needed_by: "Older mods and tools",
        url: "https://download.microsoft.com/download/1/6/5/165255E7-1014-4D0A-B094-B6A430A6BFFC/vcredist_x86.exe",
        sha256: "99dce3c841cc6028560830f7866c9ce2928c98cf3256892ef8e6cf755147b0d8",
        args: "/q /norestart",
        probe: "msvcr100.dll",
    },
    Runtime {
        name: "Visual C++ 2012 Update 4",
        needed_by: "The Nameless Mod (DXOgg music) and DXEngine",
        url: "https://download.microsoft.com/download/1/6/B/16B06F60-3B20-4FF2-B699-5E9B7962F9AE/VSU_4/vcredist_x86.exe",
        sha256: "b924ad8062eaf4e70437c8be50fa612162795ff0839479546ce907ffa8d6e386",
        args: "/q /norestart",
        probe: "msvcr110.dll",
    },
    Runtime {
        name: "Visual C++ 2013",
        needed_by: "Some newer mods and tools",
        url: "https://download.microsoft.com/download/0/5/6/056dcda9-d667-4e27-8001-8a0c6971d6b1/vcredist_x86.exe",
        sha256: "89f4e593ea5541d1c53f983923124f9fd061a1c0c967339109e375c661573c17",
        args: "/q /norestart",
        probe: "msvcr120.dll",
    },
    Runtime {
        name: "Visual C++ 2015-2022",
        needed_by: "Modern tools and renderers",
        url: "https://download.visualstudio.microsoft.com/download/pr/e9604e21-4b79-4096-a4b3-1b63d4b55b4d/0C09F2611660441084CE0DF425C51C11E147E6447963C3690F97E0B25C55ED64/VC_redist.x86.exe",
        sha256: "0c09f2611660441084ce0df425c51c11e147e6447963c3690f97e0b25c55ed64",
        args: "/q /norestart",
        probe: "vcruntime140.dll",
    },
    Runtime {
        name: "DirectX 9 (June 2010)",
        needed_by: "Direct3D 9 renderers (d3dx9_43.dll)",
        url: "https://download.microsoft.com/download/1/7/1/1718CCC4-6315-4D8E-9543-8E28A4E18C4C/dxwebsetup.exe",
        sha256: "2cf71d098c608c56e07f4655855a886c3102553f648df88458df616b26fd612f",
        args: "/Q",
        probe: "d3dx9_43.dll",
    },
];

/// Index of Visual C++ 2012 in [`RUNTIMES`].
pub(crate) const VC2012: usize = 2;

/// Whether the runtime is installed: `None` when it cannot be told (or off Windows).
pub(crate) fn present(runtime: &Runtime) -> Option<bool> {
    #[cfg(windows)]
    {
        let root = PathBuf::from(
            std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()),
        );
        if runtime.probe.is_empty() {
            // VC++ 2008 installs side-by-side assemblies under WinSxS.
            let winsxs = root.join("WinSxS");
            let found = std::fs::read_dir(&winsxs).ok().is_some_and(|rd| {
                rd.flatten().any(|e| {
                    e.file_name()
                        .to_str()
                        .is_some_and(|n| n.to_ascii_lowercase().starts_with("x86_microsoft.vc90.crt_"))
                })
            });
            return Some(found);
        }
        Some(
            root.join("SysWOW64").join(runtime.probe).is_file()
                || root.join("System32").join(runtime.probe).is_file(),
        )
    }
    #[cfg(not(windows))]
    {
        let _ = runtime;
        None
    }
}

/// Downloads, verifies and runs one runtime elevated (Windows asks permission). `Ok(true)` = a restart is needed.
#[cfg(windows)]
pub(crate) fn install_runtime(
    runtime: &Runtime,
    tx: &std::sync::mpsc::Sender<JobMsg>,
) -> Result<bool, String> {
    let name = runtime.name;
    let dir = std::env::temp_dir().join("deusexe-runtimes");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("setup.exe");
    download::download_with_progress(runtime.url, &file, |done, total| {
        if total > 0 {
            let _ = tx.send(JobMsg::Progress(done as f32 / total as f32));
        }
    })?;
    if deusexe_modkit::tool::sha256_of(&file)? != runtime.sha256 {
        let _ = std::fs::remove_file(&file);
        return Err(format!(
            "{name}: the download does not match its pinned checksum; deleted."
        ));
    }
    let script = format!(
        "(Start-Process -FilePath '{}' -ArgumentList '{}' -Verb RunAs -Wait -PassThru).ExitCode",
        file.display(),
        runtime.args
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .map_err(|e| format!("{name}: could not start the installer: {e}"))?;
    let _ = std::fs::remove_file(&file);
    // 0 = installed, 1638 = a newer one is already there, 3010 = installed, restart needed.
    match String::from_utf8_lossy(&out.stdout).trim() {
        "0" | "1638" => Ok(false),
        "3010" => Ok(true),
        other => Err(format!(
            "{name}: the installer did not finish (exit code '{other}'). Was the permission prompt declined?"
        )),
    }
}

/// Runtimes the install of `kind` ("nameless" or "dxengine") wants, as indexes into [`RUNTIMES`]: DXOgg imports the
/// 2012 runtime, and the Nameless Mod's TNMNative links the 2008 one (boost_regex-vc90).
pub(crate) fn wanted_by(kind: &str) -> &'static [usize] {
    match kind {
        "nameless" => &[0, VC2012],
        "dxengine" => &[VC2012],
        _ => &[],
    }
}

/// Whether the install dialog should offer to add runtimes for `kind` (Windows, and one is missing or unknowable).
pub(crate) fn offer_for(kind: &str) -> bool {
    cfg!(windows)
        && wanted_by(kind)
            .iter()
            .any(|&i| present(&RUNTIMES[i]) != Some(true))
}

/// Last step of an install the user agreed to: adds the wanted runtimes that are not there. Never fails the install.
pub(crate) fn ensure_runtimes(tx: &std::sync::mpsc::Sender<JobMsg>, kind: &str) -> String {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut note = String::new();
    #[cfg(windows)]
    for &index in wanted_by(kind) {
        let runtime = &RUNTIMES[index];
        if present(runtime) == Some(true) {
            continue;
        }
        match install_runtime(runtime, tx) {
            Ok(false) => note.push_str(&format!(" {} installed.", runtime.name)),
            Ok(true) => note.push_str(&format!(
                " {} installed; restart Windows before playing.",
                runtime.name
            )),
            Err(error) => note.push_str(&format!(
                " Could not add {} ({error}); use the Runtimes tab.",
                runtime.name
            )),
        }
    }
    #[cfg(not(windows))]
    let _ = (tx, kind);
    note
}

impl App {
    pub(crate) fn runtimes_ui(&mut self, ui: &mut Ui) {
        panel(ui, "RUNTIMES", |ui| {
            ui.label(
                RichText::new(
                    "32-bit Microsoft libraries that games and mods load. Installing over an existing copy is harmless. \
                     The Nameless Mod and DXEngine get Visual C++ 2012 automatically.",
                )
                .color(DIM)
                .size(12.0),
            );
            ui.add_space(6.0);
            if !cfg!(windows) {
                ui.label(
                    RichText::new("Windows only: on Linux and Steam Deck, Proton provides these.")
                        .color(DIM),
                );
                return;
            }
            let idle = self.job.is_none();
            let mut chosen = None;
            for (index, runtime) in RUNTIMES.iter().enumerate() {
                row(ui, runtime.name, |ui| {
                    ui.label(RichText::new(runtime.needed_by).color(DIM).size(12.0));
                    match present(runtime) {
                        Some(true) => {
                            chip(ui, "INSTALLED", GREEN);
                            if ui.add_enabled(idle, egui::Button::new("REINSTALL")).clicked() {
                                chosen = Some(index);
                            }
                        }
                        Some(false) => {
                            chip(ui, "MISSING", AMBER);
                            if ui.add_enabled(idle, egui::Button::new("INSTALL")).clicked() {
                                chosen = Some(index);
                            }
                        }
                        None => {
                            if ui.add_enabled(idle, egui::Button::new("INSTALL")).clicked() {
                                chosen = Some(index);
                            }
                        }
                    }
                });
            }
            if let Some(index) = chosen {
                self.install_runtime_job(index);
            }
        });
    }

    #[cfg(windows)]
    fn install_runtime_job(&mut self, index: usize) {
        let runtime = &RUNTIMES[index];
        self.start_job(format!("Installing {}…", runtime.name), move |tx| {
            install_runtime(runtime, tx).map(|restart| {
                if restart {
                    format!("{} installed; restart Windows to finish.", runtime.name)
                } else {
                    format!("{} installed.", runtime.name)
                }
            })
        });
    }

    #[cfg(not(windows))]
    fn install_runtime_job(&mut self, _index: usize) {}
}
