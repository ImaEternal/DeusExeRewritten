//! Crash recovery, as the original launcher does it: the game drops
//! `Running.ini` in `System` at start and removes it on a clean exit, so a
//! file left behind means the last session ended badly.

use crate::*;

/// The sentinel file in `System`, whatever case a copied install gave it.
fn sentinel(system_dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(system_dir)
        .ok()?
        .flatten()
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case("Running.ini")
        })
        .map(|entry| entry.path())
}

pub(crate) fn crashed_last_time(system_dir: &Path) -> bool {
    sentinel(system_dir).is_some()
}

/// Where the last run's end is recorded, beside `launcher.ini`.
fn last_run_file(config_path: &Path) -> PathBuf {
    config_path.with_file_name("LastRun.ini")
}

/// Waits for the game on a thread and notes how it ended, so Recovery can say
/// more than "it did not exit cleanly".
pub(crate) fn watch_exit(mut child: std::process::Child, config_path: PathBuf) {
    std::thread::spawn(move || {
        let end = match child.wait() {
            Ok(status) => status.code().map_or("signal".to_owned(), |c| c.to_string()),
            Err(error) => format!("unknown ({error})"),
        };
        let _ = std::fs::write(
            last_run_file(&config_path),
            format!("[LastRun]\nExit={end}\n"),
        );
        crate::tray::show();
    });
}

/// Plain-language reading of the Windows start-up failures people hit most.
pub(crate) fn windows_hint(code: u32) -> Option<&'static str> {
    match code {
        0xC000_007B => Some(
            "a program or DLL of the wrong kind (32-bit and 64-bit mixed). Reinstall the Visual C++ x64 runtime, and check no 32-bit copy of the engine's DLLs sits in the game or System folder.",
        ),
        0xC000_0135 => Some("a required DLL is missing. Install the Visual C++ runtime."),
        0xC000_0005 => Some("the program crashed on a bad memory access."),
        _ => None,
    }
}

/// "exit code 3" style note from the last recorded run, if any.
pub(crate) fn last_run_note(config_path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(last_run_file(config_path)).ok()?;
    let code = text.lines().find_map(|l| l.strip_prefix("Exit="))?.trim();
    Some(match code {
        "0" => "The game last exited with code 0, a normal end.".to_owned(),
        "signal" => "The game was ended by the system.".to_owned(),
        other => match other.parse::<u32>().ok().and_then(windows_hint) {
            Some(hint) => format!("The game last exited with code {other}: {hint}"),
            None => format!("The game last exited with code {other}."),
        },
    })
}

impl App {
    pub(crate) fn dismiss_recovery(&mut self) {
        if let Some(path) = sentinel(&self.paths.system_dir) {
            let _ = std::fs::remove_file(path);
        }
        self.recovery = false;
    }

    /// Moves the two config files aside as `.bak`; the game rebuilds them from
    /// `Default.ini` and `DefUser.ini` on its next start.
    pub(crate) fn reset_config(&mut self) {
        let mut moved = 0;
        for file in [&self.paths.system_ini, &self.paths.user_ini] {
            if file.is_file() {
                let mut backup = file.as_os_str().to_owned();
                backup.push(".bak");
                let backup = std::path::PathBuf::from(backup);
                // Never overwrite an earlier backup: it may hold the user's real config.
                let backup = (0..)
                    .map(|n| match n {
                        0 => backup.clone(),
                        n => backup.with_extension(format!("bak{n}")),
                    })
                    .find(|p| !p.exists())
                    .unwrap_or(backup);
                if std::fs::rename(file, backup).is_ok() {
                    moved += 1;
                }
            }
        }
        self.settings = load_settings(&self.paths);
        self.mode = Mode::from_settings(&self.settings);
        self.dismiss_recovery();
        self.notice = Some(format!("Config reset ({moved} file(s) saved as .bak)."));
        self.error = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_run_note_reads_the_recorded_code() {
        let dir = std::env::temp_dir().join(format!("deusexe-lastrun-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("launcher.ini");
        assert_eq!(last_run_note(&config), None);
        std::fs::write(dir.join("LastRun.ini"), "[LastRun]\nExit=3\n").unwrap();
        assert_eq!(
            last_run_note(&config).as_deref(),
            Some("The game last exited with code 3.")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn known_windows_codes_get_a_hint() {
        assert!(windows_hint(0xC000_007B).unwrap().contains("32-bit"));
        assert!(windows_hint(3).is_none());
    }

    #[test]
    fn finds_the_sentinel_in_any_case() {
        let dir = std::env::temp_dir().join(format!("deusexe-recovery-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!crashed_last_time(&dir));
        std::fs::write(dir.join("RUNNING.INI"), b"").unwrap();
        assert!(crashed_last_time(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
