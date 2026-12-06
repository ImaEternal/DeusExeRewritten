//! Files the game cannot start without; a short list beats a crash dialog.

use crate::*;

const REQUIRED: [&str; 7] = [
    "System/Core.u",
    "System/Engine.u",
    "System/Extension.u",
    "System/DeusEx.u",
    "System/DeusExUI.u",
    "System/Default.ini",
    "System/DefUser.ini",
];

/// Required files missing under `game_root`, matched in any letter case.
pub(crate) fn missing_files(game_root: &Path) -> Vec<String> {
    let listing = |dir: &str| -> Vec<String> {
        std::fs::read_dir(game_root.join(dir))
            .map(|entries| {
                entries
                    .flatten()
                    .map(|e| e.file_name().to_string_lossy().to_ascii_lowercase())
                    .collect()
            })
            .unwrap_or_default()
    };
    let system = listing("System");
    let mut missing: Vec<String> = REQUIRED
        .iter()
        .filter(|path| {
            let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
            !system.contains(&name)
        })
        .map(|p| (*p).to_owned())
        .collect();
    if !listing("Maps").contains(&"dx.dx".to_owned()) {
        missing.push("Maps/DX.dx".to_owned());
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_what_is_absent_in_any_case() {
        let dir = std::env::temp_dir().join(format!("deusexe-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("System")).unwrap();
        std::fs::create_dir_all(dir.join("Maps")).unwrap();
        std::fs::write(dir.join("System/CORE.U"), b"").unwrap();
        std::fs::write(dir.join("Maps/dx.DX"), b"").unwrap();
        let missing = missing_files(&dir);
        assert!(
            !missing
                .iter()
                .any(|m| m.ends_with("Core.u") || m.ends_with("DX.dx"))
        );
        assert!(missing.contains(&"System/Engine.u".to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
