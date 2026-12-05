//! The C ABI plugins are built against, matching `DeusExePlugin.h`, plus the
//! `PluginList.ini` rules the launcher applies before the engine exists.

use std::ffi::c_void;
use std::path::{Path, PathBuf};

use deusexe_core::ini::Ini;

pub const ABI_VERSION: u32 = 1;
pub const ENTRYPOINT: &str = "DeusExePluginMain";
pub const MAX_PLUGINS: usize = 32;
pub const PLUGIN_LIST: &str = "PluginList.ini";

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    PreAppInit = 0,
    PostAppInit = 1,
    PreEngineInit = 2,
    PostEngineInit = 3,
    ViewportCreated = 4,
    PreMainLoop = 5,
    Shutdown = 6,
}

#[repr(C)]
#[derive(Debug)]
pub struct Context {
    pub struct_size: u32,
    pub event: u32,
    /// UTF-16, null terminated. Never null during a callback.
    pub cmd_line: *const u16,
    /// `UEngine*`, null before `PreEngineInit`.
    pub engine: *mut c_void,
    /// `UViewport*`, null before `ViewportCreated`.
    pub viewport: *mut c_void,
    /// `HWND`, null before `ViewportCreated`.
    pub window: *mut c_void,
}

/// Signature of the exported, undecorated entry point. Called once per event,
/// in PluginList order.
pub type EntryFn = unsafe extern "C" fn(abi_version: u32, context: *const Context);

impl Context {
    pub fn size(&self) -> u32 {
        self.struct_size
    }
}

/// Reads `[<base>.Plugins]` in file order, keeping repeated `Plugin=` keys and
/// rooting relative entries in the System directory.
pub fn read_plugin_list(ini: &Ini, base_section: &str, system_dir: &Path) -> Vec<PathBuf> {
    let section = format!("{base_section}.Plugins");
    let mut plugins = Vec::new();

    for entry in ini.entries() {
        if entry.section.eq_ignore_ascii_case(&section)
            && entry.key.eq_ignore_ascii_case("Plugin")
            && !entry.value.is_empty()
            && plugins.len() < MAX_PLUGINS
        {
            plugins.push(resolve(entry.value, system_dir));
        }
    }
    plugins
}

fn resolve(value: &str, system_dir: &Path) -> PathBuf {
    let value = value.trim();
    let absolute = Path::new(value).is_absolute()
        || value.starts_with("\\\\")
        || value.as_bytes().get(1) == Some(&b':')
        || value.starts_with('/');
    if absolute {
        PathBuf::from(value)
    } else {
        system_dir.join(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "[DeusExe.Plugins]\r\n; comment\r\nPlugin=One.dll\r\nplugin = C:\\Tools\\Two.dll\r\nPlugin=Parts\\Three.dll\r\nOther=no\r\nPlugin=\r\n";

    #[test]
    fn keeps_order_case_and_relative_paths() {
        let ini = Ini::parse(LIST);
        let plugins = read_plugin_list(&ini, "DeusExe", Path::new("C:/Deus Ex/System"));
        assert_eq!(
            plugins,
            vec![
                PathBuf::from("C:/Deus Ex/System/One.dll"),
                PathBuf::from("C:\\Tools\\Two.dll"),
                PathBuf::from(r"C:/Deus Ex/System/Parts\Three.dll"),
            ]
        );
    }

    #[test]
    fn caps_the_list_at_the_original_limit() {
        let mut text = String::from("[DeusExe.Plugins]\n");
        for i in 0..40 {
            text.push_str(&format!("Plugin=p{i}.dll\n"));
        }
        let ini = Ini::parse(&text);
        assert_eq!(
            read_plugin_list(&ini, "DeusExe", Path::new(".")).len(),
            MAX_PLUGINS
        );
    }

    #[test]
    fn abi_layout_matches_the_32_bit_game() {
        if cfg!(target_pointer_width = "32") {
            assert_eq!(std::mem::size_of::<Context>(), 28);
        }
        assert_eq!(std::mem::size_of::<Event>(), 4);
    }
}
