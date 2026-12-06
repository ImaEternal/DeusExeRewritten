//! Finds a Deus Ex installation on Windows.
//!
//! Resolution order: an explicit path, `DEUSEX_DIR`, Steam libraries, then
//! common install locations. The game ships as a 32-bit Windows executable.

use std::path::{Path, PathBuf};

pub const STEAM_APP_ID: &str = "6910";
pub const EXE_RELATIVE: &str = "System/DeusEx.exe";
const GAME_DIRS: [&str; 2] = ["Deus Ex", "Deus Ex GOTY"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Install {
    pub game_root: PathBuf,
    pub system_dir: PathBuf,
    pub executable: PathBuf,
    pub documents_dir: PathBuf,
    pub source: Source,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Explicit,
    Environment,
    Steam(PathBuf),
    Common(PathBuf),
}

impl Install {
    /// Opens an install from either the game root or its System directory.
    pub fn open(path: &Path) -> Option<Self> {
        let system = if path
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("System"))
        {
            path.to_path_buf()
        } else {
            path.join("System")
        };
        let root = system.parent()?.to_path_buf();
        if !system.join("DeusEx.exe").is_file() {
            return None;
        }
        Self::new(root, Source::Explicit)
    }

    fn new(game_root: PathBuf, source: Source) -> Option<Self> {
        let system_dir = game_root.join("System");
        let executable = system_dir.join("DeusEx.exe");
        if !executable.is_file() {
            return None;
        }
        let documents_dir = dirs::document_dir().unwrap_or_else(|| game_root.clone());
        Some(Self {
            game_root,
            system_dir,
            executable,
            documents_dir,
            source,
        })
    }

    pub fn documents_game_dir(&self) -> PathBuf {
        self.documents_dir.join("Deus Ex")
    }
}

/// Finds the install from the running executable's location: either the
/// launcher sits in `System`, or next to a `System` folder.
pub fn detect_from_exe() -> Option<Install> {
    let exe = std::env::current_exe().ok()?;
    detect_in_dir(exe.parent()?)
}

fn detect_in_dir(dir: &Path) -> Option<Install> {
    let system = if dir
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("System"))
    {
        dir.to_path_buf()
    } else if dir.join("System").join("DeusEx.exe").is_file() {
        dir.join("System")
    } else {
        return None;
    };
    let root = system.parent()?.to_path_buf();
    Install::new(root, Source::Explicit)
}

/// The Steam edition's untouched game exe. Its `DeusEx.exe` can be a Steam-aware
/// launcher that prints "Failed to find Steam" when run directly.
pub const ORIGINAL_EXE: &str = "DeusEx 1112fm (Original EXE).exe";

impl Install {
    /// Every game exe present: `DeusEx.exe` and the original-exe copy, if any.
    pub fn game_exes(&self) -> Vec<PathBuf> {
        let mut exes = vec![self.executable.clone()];
        for dir in [
            self.system_dir.clone(),
            self.system_dir.join("Alternative EXEs"),
        ] {
            let original = dir.join(ORIGINAL_EXE);
            if original.is_file() {
                exes.push(original);
            }
        }
        exes
    }

    /// The exe to run directly: on a Steam install the original-exe copy when it
    /// exists, otherwise `DeusEx.exe`.
    pub fn launch_exe(&self) -> PathBuf {
        if is_steam_install(self)
            && let Some(original) = self.game_exes().into_iter().nth(1)
        {
            return original;
        }
        self.executable.clone()
    }
}

/// Steam installs need to be started by Steam, otherwise their DeusEx.exe
/// prints "Failed to find Steam" and exits.
pub fn is_steam_install(install: &Install) -> bool {
    matches!(install.source, Source::Steam(_))
        || install
            .game_root
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains("steamapps")
        || install.game_root.join("steam_appid.txt").is_file()
}

pub fn steam_executable() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("STEAM_EXE") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    for root in steam_roots() {
        let candidate = root.join("steam.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
        let candidate = root.join("steam");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn discover(explicit: Option<&Path>) -> Option<Install> {
    if let Some(dir) = explicit {
        return Install::new(dir.to_path_buf(), Source::Explicit);
    }
    if let Some(dir) = std::env::var_os("DEUSEX_DIR")
        && let Some(install) = Install::new(PathBuf::from(dir), Source::Environment)
    {
        return Some(install);
    }

    for steam_root in steam_roots() {
        for library in library_roots(&steam_root) {
            for name in GAME_DIRS {
                let root = library.join("steamapps").join("common").join(name);
                if let Some(install) = Install::new(root, Source::Steam(library.clone())) {
                    return Some(install);
                }
            }
        }
    }

    for dir in common_roots() {
        if let Some(install) = Install::new(dir.clone(), Source::Common(dir)) {
            return Some(install);
        }
    }
    None
}

pub fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = std::env::var_os("STEAM_ROOT") {
        roots.push(PathBuf::from(dir));
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(dir) = std::env::var_os(var) {
            roots.push(PathBuf::from(dir).join("Steam"));
        }
    }
    roots
}

/// The root itself plus every library listed in `libraryfolders.vdf`.
pub fn library_roots(steam_root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![steam_root.to_path_buf()];
    let vdf = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(text) = std::fs::read_to_string(vdf) {
        for path in parse_library_folders(&text) {
            if !roots.contains(&path) {
                roots.push(path);
            }
        }
    }
    roots
}

/// Minimal VDF reader: every `"path" "..."` pair, plus the older numeric-key
/// form where `"1" "D:\\Steam"` lists a library. Values are unescaped.
pub fn parse_library_folders(text: &str) -> Vec<PathBuf> {
    let tokens = tokenize(text);
    let mut paths = Vec::new();
    let mut i = 0;
    while i + 1 < tokens.len() {
        let key = &tokens[i];
        let value = &tokens[i + 1];
        let is_path_key = key.eq_ignore_ascii_case("path");
        let is_old_index = key.chars().all(|c| c.is_ascii_digit()) && looks_like_path(value);
        if is_path_key || is_old_index {
            paths.push(PathBuf::from(value));
            i += 2;
        } else {
            i += 1;
        }
    }
    paths
}

fn common_roots() -> Vec<PathBuf> {
    vec![
        PathBuf::from(r"C:\GOG Games\Deus Ex"),
        PathBuf::from(r"C:\Deus Ex"),
    ]
}

fn looks_like_path(value: &str) -> bool {
    value.contains('\\') || value.contains('/') || value.as_bytes().get(1) == Some(&b':')
}

fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let mut token = String::new();
                let mut escaped = false;
                for c in chars.by_ref() {
                    if escaped {
                        token.push(c);
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == '"' {
                        break;
                    } else {
                        token.push(c);
                    }
                }
                tokens.push(token);
            }
            '{' | '}' => tokens.push(c.to_string()),
            c if c.is_whitespace() => {}
            c => {
                let mut token = c.to_string();
                for c in chars.by_ref() {
                    if c.is_whitespace() || c == '"' || c == '{' || c == '}' {
                        break;
                    }
                    token.push(c);
                }
                tokens.push(token);
            }
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("deusexe-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_both_library_vdf_formats() {
        let text = r#"
"libraryfolders"
{
    "0"
    {
        "path"        "C:\\Program Files (x86)\\Steam"
        "apps" { "6910" "123" }
    }
    "1"
    {
        "path"        "D:\\SteamLibrary"
    }
    "2"  "E:\\OldLibrary"
}
"#;
        let paths = parse_library_folders(text);
        assert_eq!(
            paths,
            vec![
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\SteamLibrary"),
                PathBuf::from(r"E:\OldLibrary"),
            ]
        );
    }

    #[test]
    fn finds_a_game_directory_and_its_documents() {
        let root = temp_dir("install");
        let system = root.join("System");
        std::fs::create_dir_all(&system).unwrap();
        std::fs::write(system.join("DeusEx.exe"), b"stub").unwrap();

        let install = Install::new(root.clone(), Source::Explicit).unwrap();
        assert_eq!(install.system_dir, system);
        assert_eq!(install.executable, system.join("DeusEx.exe"));
        assert!(install.documents_game_dir().ends_with("Deus Ex"));
    }

    #[test]
    fn detects_a_launcher_inside_system() {
        let root = temp_dir("exe-detect");
        let system = root.join("System");
        std::fs::create_dir_all(&system).unwrap();
        std::fs::write(system.join("DeusEx.exe"), b"stub").unwrap();
        let install = detect_in_dir(&system).unwrap();
        assert_eq!(install.game_root, root);
        assert_eq!(install.system_dir, system);
    }

    #[test]
    fn rejects_directories_without_the_game() {
        let root = temp_dir("empty");
        assert!(Install::new(root, Source::Explicit).is_none());
    }

    #[test]
    fn steam_installs_run_the_original_exe_when_it_is_there() {
        let dir = std::env::temp_dir().join(format!("dx-orig-exe-{}", std::process::id()));
        let system = dir
            .join("steamapps")
            .join("common")
            .join("Deus Ex")
            .join("System");
        std::fs::create_dir_all(&system).unwrap();
        std::fs::write(system.join("DeusEx.exe"), b"x").unwrap();
        let install = Install::open(system.parent().unwrap()).unwrap();
        assert_eq!(install.launch_exe(), install.executable);
        std::fs::write(system.join(ORIGINAL_EXE), b"x").unwrap();
        assert_eq!(install.launch_exe(), system.join(ORIGINAL_EXE));
        assert_eq!(install.game_exes().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
