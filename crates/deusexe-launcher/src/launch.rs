use crate::*;

/// What the original launcher's Safe Mode passes: no audio, the software
/// renderer, default resolution, and no CPU extensions or joystick.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) const SAFE_FLAGS: [&str; 9] = [
    "-nosound",
    "-no3dsound",
    "-nohard",
    "-noddraw",
    "-defaultres",
    "-nommx",
    "-nokni",
    "-nok6",
    "-nojoy",
];

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn extra_flags(safe: bool) -> &'static [&'static str] {
    if safe { &SAFE_FLAGS } else { &[] }
}

impl App {
    pub(crate) fn launch_game(&mut self, safe: bool) {
        if self.install.is_none() {
            self.error = Some("No Deus Ex install found. Set DEUSEX_DIR.".into());
            return;
        }
        let engine = self
            .engine_states
            .get(&self.active_engine)
            .and_then(|state| state.as_ref())
            .zip(engines::def(&self.active_engine));
        if let Some((state, def)) = engine {
            let issues = engines::diagnose(&state.exe, state.files.as_deref());
            if !issues.is_empty() {
                self.error = Some(format!("{} cannot start: {}", def.name, issues.join("; ")));
                return;
            }
        }
        self.sync_mode();
        let replacement = self.borderless_ok;
        if let Err(error) = persist(
            &self.paths,
            &self.game_root,
            &self.config_file_setting,
            &self.settings,
            &self.active_engine,
            replacement,
        ) {
            self.error = Some(format!("Could not save settings before launch: {error}"));
            return;
        }
        let Some(install) = &self.install else {
            return;
        };
        let steam = platform::steam_executable();
        let engine = self
            .engine_states
            .get(&self.active_engine)
            .and_then(|state| state.as_ref())
            .zip(engines::def(&self.active_engine));
        let mut plan = plan_launch(
            install,
            &self.settings,
            safe,
            steam.as_deref(),
            platform::is_steam_install(install),
            engine.map(|(state, def)| (def, state.exe.as_path())),
        );
        if let Some((state, def)) = engine
            && def.id == "surreal"
            && let Some(engine_dir) = state.exe.parent()
            && let Some(stage) = prepare_surreal_root(
                &install.game_root,
                &self.paths.data_dir_or_game_root().join("Save"),
                engine_dir,
            )
        {
            plan.args = (def.args)(&stage);
            plan.cwd = stage;
        }
        // When the unified DeusEx.exe hosts this launcher, spawn itself with
        // `--play` directly instead of bouncing through Steam into the UI again.
        if cfg!(windows)
            && engine.is_none()
            && mod_launcher(&install.game_root, &self.settings.active_mod).is_none()
            && let Ok(self_exe) = std::env::current_exe()
            && self_exe.parent() == Some(install.system_dir.as_path())
        {
            let flags = extra_flags(safe).iter().map(|f| (*f).to_owned());
            let mod_args = (!self.settings.active_mod.is_empty())
                .then(|| ["-gamename".to_owned(), self.settings.active_mod.clone()])
                .into_iter()
                .flatten();
            plan = LaunchPlan {
                program: self_exe,
                args: std::iter::once("--play".to_owned())
                    .chain(flags)
                    .chain(mod_args)
                    .collect(),
                cwd: install.system_dir.clone(),
                env: Vec::new(),
            };
        }
        if let Some((state, def)) = engine {
            if def.id == "dxrust" {
                let target = state.exe.with_file_name("settings.txt");
                sync_dxrust_settings(&self.settings, Some(&target));
            }
        }
        // An engine gets a clean DLL search path: its own folder, then Windows'
        // own. A stray 32-bit copy of a DLL on the user's PATH is what turns
        // into the 0xC000007B start-up error.
        #[cfg(windows)]
        let plan = {
            let mut plan = plan;
            if let Some((state, _)) = engine {
                let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
                let engine_dir = state.exe.parent().unwrap_or(&plan.cwd);
                plan.env.push((
                    "PATH".into(),
                    format!("{};{root}\\System32;{root}", engine_dir.display()),
                ));
            }
            plan
        };
        // The game's own exe is told not to let Windows scale its window.
        if engine.is_none()
            && let Some(install) = &self.install
        {
            let mut exes = install.game_exes();
            if let Some(mod_exe) = mod_launcher(&install.game_root, &self.settings.active_mod)
                && !exes.iter().any(|e| e == &mod_exe)
            {
                exes.push(mod_exe);
            }
            if let Some(error) = exes
                .iter()
                .find_map(|exe| display_fix::set_dpi_aware(exe, self.dpi_fix).err())
            {
                self.error = Some(format!(
                    "Could not set the display compatibility flag: {error}"
                ));
            }
        }
        let (program, args) = compat_command(&plan);
        match std::process::Command::new(&program)
            .args(&args)
            .envs(plan.env.iter().map(|(k, v)| (k, v)))
            .current_dir(&plan.cwd)
            .spawn()
        {
            Ok(child) => {
                if tray::is_game_process(&plan.program) {
                    self.tray = tray::hide();
                }
                watch_exit(child, self.config_path.clone());
                self.error = None;
                self.notice = Some(if safe {
                    "Game started in safe mode.".into()
                } else {
                    "Game started.".into()
                });
            }
            Err(error) => {
                self.notice = None;
                self.error = Some(format!(
                    "Could not launch {}: {error}",
                    plan.program.display()
                ));
            }
        }
    }

    pub(crate) fn open_folder(&mut self, path: &Path) {
        #[cfg(windows)]
        let result = std::process::Command::new("explorer").arg(path).spawn();
        #[cfg(target_os = "macos")]
        let result = std::process::Command::new("open").arg(path).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let result = std::process::Command::new("xdg-open").arg(path).spawn();
        match result {
            Ok(_) => self.notice = Some(format!("Opened {}.", path.display())),
            Err(error) => self.error = Some(format!("Could not open folder: {error}")),
        }
    }
}

fn link_dir(link: &Path, target: &Path) {
    if link.exists() || !target.is_dir() {
        return;
    }
    #[cfg(windows)]
    {
        let _ = deusexe_modkit::download::quiet(&mut std::process::Command::new("cmd"))
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output();
    }
    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::symlink(target, link);
    }
}

/// SurrealEngine hashes `System/DeusEx.exe` to identify Deus Ex; when replaced,
/// stage a lightweight linked root using `DeusEx.exe.stock.bak` and junctions.
fn prepare_surreal_root(game_root: &Path, save_dir: &Path, engine_dir: &Path) -> Option<PathBuf> {
    let sys = game_root.join("System");
    let stock_bak = sys.join("DeusEx.exe.stock.bak");
    if !stock_bak.is_file() {
        return None;
    }
    let stage = engine_dir.join("game_link");
    let stage_sys = stage.join("System");
    std::fs::create_dir_all(&stage_sys).ok()?;
    let staged_exe = stage_sys.join("DeusEx.exe");
    if !staged_exe.is_file() {
        std::fs::copy(&stock_bak, &staged_exe).ok()?;
    }
    link_dir(&stage.join("RealSystem"), &sys);
    for folder in ["Maps", "Textures", "Sounds", "Music", "Help"] {
        link_dir(&stage.join(folder), &game_root.join(folder));
    }
    let _ = std::fs::create_dir_all(save_dir);
    link_dir(&stage.join("Save"), save_dir);
    for ini_name in ["Default.ini", "DeusEx.ini", "DefUser.ini", "User.ini"] {
        let src = sys.join(ini_name);
        if src.is_file()
            && let Ok(raw) = std::fs::read(&src)
        {
            let text = String::from_utf8_lossy(&raw)
                .replace("..\\System\\", "..\\RealSystem\\")
                .replace("../System/", "../RealSystem/");
            let _ = std::fs::write(stage_sys.join(ini_name), text.as_bytes());
        }
    }
    Some(stage)
}

pub(crate) fn open_file(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let result = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = std::process::Command::new("xdg-open").arg(path).spawn();
    result
        .map(|_| ())
        .map_err(|error| format!("Could not open {}: {error}", path.display()))
}

/// Mods such as TNM and Revision ship their own `Launch.exe`; it sets up
/// state that a bare `-gamename` launch does not.
pub(crate) fn mod_launcher(game_root: &Path, active_mod: &str) -> Option<PathBuf> {
    if active_mod.is_empty() {
        return None;
    }
    // Stand-alone clients such as DXMP keep their launcher in System.
    for relative in ["Launch.exe", "System/Launch.exe"] {
        let launch = game_root.join(active_mod).join(relative);
        if launch.is_file() {
            return Some(launch);
        }
    }
    // Mods unpacked into the game folder start from their own exe in System.
    deusexe_modkit::MODS
        .iter()
        .filter_map(|m| m.overlay)
        .find(|(folder, _)| folder.eq_ignore_ascii_case(active_mod))
        .map(|(_, exe)| game_root.join(exe))
        .filter(|exe| exe.is_file())
}

#[cfg(test)]
mod launcher_tests {
    use super::*;

    #[test]
    fn finds_a_mod_launcher_only_when_two_components_exist() {
        let dir = std::env::temp_dir().join(format!("deusexe-launch-test-{}", std::process::id()));
        let mod_dir = dir.join("TNM");
        std::fs::create_dir_all(&mod_dir).unwrap();
        assert_eq!(mod_launcher(&dir, ""), None);
        assert_eq!(mod_launcher(&dir, "TNM"), None);
        std::fs::write(mod_dir.join("Launch.exe"), b"").unwrap();
        assert_eq!(mod_launcher(&dir, "TNM"), Some(mod_dir.join("Launch.exe")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn overlay_mods_start_from_their_own_exe() {
        let dir =
            std::env::temp_dir().join(format!("deusexe-overlay-launch-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("System")).unwrap();
        assert_eq!(mod_launcher(&dir, "TNM2"), None);
        std::fs::write(dir.join("System/TNM.exe"), b"").unwrap();
        assert_eq!(mod_launcher(&dir, "TNM2"), Some(dir.join("System/TNM.exe")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn surreal_staging_copies_stock_exe_and_rewrites_paths() {
        let dir = std::env::temp_dir().join(format!("deusexe-surreal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let game = dir.join("game");
        let sys = game.join("System");
        let eng = dir.join("eng");
        let save = game.join("Save");
        std::fs::create_dir_all(&sys).unwrap();
        std::fs::create_dir_all(&eng).unwrap();
        assert!(prepare_surreal_root(&game, &save, &eng).is_none());

        std::fs::write(sys.join("DeusEx.exe.stock.bak"), b"stock-exe").unwrap();
        std::fs::write(sys.join("Default.ini"), b"Paths=..\\System\\*.u\n").unwrap();
        let stage = prepare_surreal_root(&game, &save, &eng).unwrap();
        assert!(save.is_dir());
        assert_eq!(
            std::fs::read(stage.join("System/DeusEx.exe")).unwrap(),
            b"stock-exe"
        );
        assert_eq!(
            std::fs::read_to_string(stage.join("System/Default.ini")).unwrap(),
            "Paths=..\\RealSystem\\*.u\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
