//! What a launch will run, decided without running it. Keeping the choice a
//! pure function makes it testable anywhere and lets `--print-command` show it.

use crate::*;

/// A process to start: program, arguments and working folder.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
}

impl LaunchPlan {
    pub(crate) fn display(&self) -> String {
        let mut parts = vec![format!("\"{}\"", self.program.display())];
        parts.extend(self.args.iter().cloned());
        let env: String = self.env.iter().map(|(k, v)| format!("{k}={v} ")).collect();
        format!("{env}{}  (in {})", parts.join(" "), self.cwd.display())
    }
}

/// What to actually spawn. Windows runs the plan as is. Elsewhere a Windows
/// program goes through a compatibility runner: `DEUSEXE_RUNNER` if set, else
/// `umu-run` (Proton), else `wine`. A Steam launch is a native program and
/// Steam applies Proton itself, which is the route on a Steam Deck.
pub(crate) fn compat_command(plan: &LaunchPlan) -> (PathBuf, Vec<String>) {
    let windows_program = plan
        .program
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if cfg!(windows) || !windows_program {
        return (plan.program.clone(), plan.args.clone());
    }
    let runner = std::env::var("DEUSEXE_RUNNER")
        .ok()
        .or_else(|| {
            ["umu-run", "wine"]
                .into_iter()
                .find(|r| on_path(r))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "wine".into());
    let mut args = vec![plan.program.display().to_string()];
    args.extend(plan.args.iter().cloned());
    (PathBuf::from(runner), args)
}

fn on_path(name: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|d| d.join(name).is_file()))
}

/// Order of preference: a mod's own `Launch.exe`, then Steam for a Steam
/// install, then the game exe itself.
pub(crate) fn plan_launch(
    install: &platform::Install,
    settings: &Settings,
    safe: bool,
    steam: Option<&Path>,
    is_steam_install: bool,
    engine: Option<(&EngineDef, &Path)>,
) -> LaunchPlan {
    let active_mod = settings.active_mod.as_str();
    // An installed engine runs in place of the stock exe; the original's
    // safe-mode flags and `-gamename` mean nothing to it.
    if let Some((def, exe)) = engine {
        let mut args = (def.args)(&install.game_root);
        if def.id == "opende" {
            args.extend([
                "--width".into(),
                settings.res_x.to_string(),
                "--height".into(),
                settings.res_y.to_string(),
            ]);
        }
        return LaunchPlan {
            program: exe.to_path_buf(),
            args,
            cwd: if def.id == "surreal" {
                install.game_root.clone()
            } else {
                exe.parent().unwrap_or(&install.game_root).to_path_buf()
            },
            env: def
                .env
                .map(|key| vec![(key.to_owned(), install.game_root.display().to_string())])
                .unwrap_or_default(),
        };
    }
    let flags = || extra_flags(safe).iter().map(|f| (*f).to_owned());
    if let Some(program) = mod_launcher(&install.game_root, active_mod) {
        let cwd = program.parent().unwrap_or(&install.game_root).to_path_buf();
        return LaunchPlan {
            program,
            args: flags().collect(),
            cwd,
            env: Vec::new(),
        };
    }
    let mod_args = || {
        (!active_mod.is_empty())
            .then(|| ["-gamename".to_owned(), active_mod.to_owned()])
            .into_iter()
            .flatten()
    };
    if is_steam_install {
        return match steam {
            Some(steam) => LaunchPlan {
                program: steam.to_path_buf(),
                args: ["-applaunch".to_owned(), platform::STEAM_APP_ID.to_owned()]
                    .into_iter()
                    .chain(flags())
                    .chain(mod_args())
                    .collect(),
                cwd: install.game_root.clone(),
                env: Vec::new(),
            },
            None => LaunchPlan {
                program: PathBuf::from("cmd"),
                args: ["/C", "start", "", "steam://rungameid/6910"]
                    .map(str::to_owned)
                    .to_vec(),
                cwd: install.game_root.clone(),
                env: Vec::new(),
            },
        };
    }
    LaunchPlan {
        program: install.launch_exe(),
        args: flags().chain(mod_args()).collect(),
        cwd: install.system_dir.clone(),
        env: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(root: &str) -> platform::Install {
        platform::Install {
            game_root: PathBuf::from(root),
            system_dir: PathBuf::from(root).join("System"),
            executable: PathBuf::from(root).join("System").join("DeusEx.exe"),
            documents_dir: PathBuf::from(root),
            source: platform::Source::Explicit,
        }
    }

    #[test]
    fn plain_launch_runs_the_exe_in_system() {
        let plan = plan_launch(&install("/g"), &Settings::default(), false, None, false, None);
        assert_eq!(plan.program, PathBuf::from("/g/System/DeusEx.exe"));
        assert!(plan.args.is_empty());
        assert_eq!(plan.cwd, PathBuf::from("/g/System"));
    }

    #[test]
    fn safe_mode_and_mod_add_their_arguments_in_order() {
        let s = Settings { active_mod: "Revision".into(), ..Settings::default() };
        let plan = plan_launch(&install("/g"), &s, true, None, false, None);
        assert_eq!(plan.args.first().map(String::as_str), Some("-nosound"));
        assert_eq!(&plan.args[plan.args.len() - 2..], ["-gamename", "Revision"]);
    }

    #[test]
    fn opende_receives_configured_resolution_flags() {
        let def = crate::engines::def("opende").unwrap();
        let exe = PathBuf::from("/e/OpenDE/deusex.exe");
        let s = Settings { res_x: 1920, res_y: 1080, ..Settings::default() };
        let plan = plan_launch(&install("/g"), &s, false, None, false, Some((def, &exe)));
        assert_eq!(plan.args, ["--width", "1920", "--height", "1080"]);
    }

    #[test]
    fn an_installed_engine_replaces_the_exe_and_ignores_safe_flags() {
        let def = crate::engines::def("dxengine").unwrap();
        let exe = PathBuf::from("/e/DXEngine/DXEngine.exe");
        let s = Settings { active_mod: "Revision".into(), ..Settings::default() };
        let plan = plan_launch(
            &install("/g"),
            &s,
            true,
            None,
            false,
            Some((def, &exe)),
        );
        assert_eq!(plan.program, exe);
        assert_eq!(plan.args, ["/g"]);
        assert_eq!(plan.cwd, PathBuf::from("/e/DXEngine"));
    }

    #[test]
    fn opende_gets_the_game_folder_through_its_environment() {
        let def = crate::engines::def("opende").unwrap();
        let exe = PathBuf::from("/e/deusex.exe");
        let plan = plan_launch(&install("/g"), &Settings::default(), false, None, false, Some((def, &exe)));
        assert_eq!(plan.env, [("DEUSEX_GAME_DATA".to_owned(), "/g".to_owned())]);
    }

    #[test]
    fn steam_installs_go_through_steam() {
        let plan = plan_launch(
            &install("/g"),
            &Settings::default(),
            false,
            Some(Path::new("/s/steam")),
            true,
            None,
        );
        assert_eq!(plan.program, PathBuf::from("/s/steam"));
        assert_eq!(plan.args[0], "-applaunch");
    }
}

#[cfg(all(test, not(windows)))]
mod compat_tests {
    use super::*;

    #[test]
    fn windows_programs_go_through_a_runner_and_native_ones_do_not() {
        let plan = |p: &str| LaunchPlan {
            program: PathBuf::from(p),
            args: vec!["-x".into()],
            cwd: PathBuf::from("/"),
            env: Vec::new(),
        };
        let (program, args) = compat_command(&plan("/g/System/DeusEx.exe"));
        assert!(
            program.ends_with("wine")
                || program.ends_with("umu-run")
                || std::env::var("DEUSEXE_RUNNER").is_ok()
        );
        assert_eq!(args, ["/g/System/DeusEx.exe", "-x"]);
        let (program, args) = compat_command(&plan("/usr/bin/steam"));
        assert_eq!(program, PathBuf::from("/usr/bin/steam"));
        assert_eq!(args, ["-x"]);
    }
}
