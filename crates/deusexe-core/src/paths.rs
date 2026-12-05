//! Where Deus Exe keeps its files.

use std::path::{Path, PathBuf};

use crate::cli::Options;

pub const FRIENDLY_GAME_NAME: &str = "Deus Ex";
pub const SYSTEM_INI: &str = "DeusEx.ini";
pub const USER_INI: &str = "User.ini";

/// All paths the configuration layer needs. `data_dir` is `None` when no
/// redirection is active, in which case the game root is used directly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GamePaths {
    pub system_dir: PathBuf,
    pub game_root: PathBuf,
    pub data_dir: Option<PathBuf>,
    pub system_ini: PathBuf,
    pub user_ini: PathBuf,
}

impl GamePaths {
    pub fn resolve(system_dir: &Path, documents_dir: Option<&Path>, opts: &Options) -> Self {
        let game_root = system_dir
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| system_dir.to_path_buf());

        let data_dir = if opts.local_data {
            if opts.game_name.is_empty() {
                None
            } else {
                Some(game_root.join(&opts.game_name))
            }
        } else {
            documents_dir.map(|docs| {
                let base = docs.join(FRIENDLY_GAME_NAME);
                if opts.game_name.is_empty() {
                    base
                } else {
                    base.join(&opts.game_name)
                }
            })
        };

        let system_ini_name = if opts.game_name.is_empty() {
            SYSTEM_INI.to_owned()
        } else {
            format!("{}.ini", opts.game_name)
        };

        let user_dir = data_dir.clone().unwrap_or_else(|| game_root.clone());
        GamePaths {
            system_dir: system_dir.to_path_buf(),
            game_root,
            system_ini: system_dir.join(system_ini_name),
            user_ini: user_dir.join(USER_INI),
            data_dir,
        }
    }

    /// The directory holding config data and save games, for "open folder".
    pub fn data_dir_or_game_root(&self) -> &Path {
        self.data_dir.as_deref().unwrap_or(&self.game_root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_layout_matches_the_original() {
        let opts = Options {
            game_name: "GMDX".into(),
            ..Default::default()
        };
        let paths = GamePaths::resolve(
            Path::new("C:/Deus Ex/System"),
            Some(Path::new("C:/Users/me/Documents")),
            &opts,
        );
        assert_eq!(
            paths.data_dir.as_deref(),
            Some(Path::new("C:/Users/me/Documents/Deus Ex/GMDX"))
        );
        assert_eq!(paths.system_ini, Path::new("C:/Deus Ex/System/GMDX.ini"));
        assert_eq!(
            paths.user_ini,
            Path::new("C:/Users/me/Documents/Deus Ex/GMDX/User.ini")
        );
    }

    #[test]
    fn local_data_stays_next_to_the_game() {
        let opts = Options {
            local_data: true,
            game_name: "Mod".into(),
            ..Default::default()
        };
        let paths = GamePaths::resolve(
            Path::new("C:/Deus Ex/System"),
            Some(Path::new("C:/Users/me/Documents")),
            &opts,
        );
        assert_eq!(paths.data_dir.as_deref(), Some(Path::new("C:/Deus Ex/Mod")));
        assert!(paths.data_dir.is_some());
    }

    #[test]
    fn plain_local_data_means_no_redirection() {
        let opts = Options {
            local_data: true,
            ..Default::default()
        };
        let paths = GamePaths::resolve(Path::new("/game/System"), None, &opts);
        assert_eq!(paths.data_dir, None);
        assert_eq!(paths.data_dir_or_game_root(), Path::new("/game"));
        assert_eq!(paths.system_ini, Path::new("/game/System/DeusEx.ini"));
    }
}
