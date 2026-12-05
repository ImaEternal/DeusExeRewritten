//! Loads and dispatches the same plugin ABI as the C++ launcher.

use std::path::Path;

use deusexe_core::ini::Ini;
use deusexe_plugin::{ABI_VERSION, Context, Event, PLUGIN_LIST, read_plugin_list};
use deusexe_win::Plugin;

pub struct PluginManager {
    plugins: Vec<Plugin>,
    command_line: Vec<u16>,
}

impl PluginManager {
    pub fn load(system_dir: &Path, base_section: &str, command_line: &str) -> Self {
        let ini = std::fs::read(system_dir.join(PLUGIN_LIST))
            .ok()
            .map(|bytes| Ini::parse_bytes(&bytes))
            .unwrap_or_default();
        let paths = read_plugin_list(&ini, base_section, system_dir);

        let mut plugins = Vec::new();
        for path in paths {
            match Plugin::load(&path) {
                Ok(plugin) => plugins.push(plugin),
                Err(error) => log(&format!("plugin skipped: {error}")),
            }
        }
        let mut wide: Vec<u16> = command_line.encode_utf16().collect();
        wide.push(0);
        Self {
            plugins,
            command_line: wide,
        }
    }

    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    /// Pointers must be null until the corresponding engine object exists.
    pub fn dispatch(
        &self,
        event: Event,
        engine: *mut std::ffi::c_void,
        viewport: *mut std::ffi::c_void,
        window: *mut std::ffi::c_void,
    ) {
        let context = Context {
            struct_size: std::mem::size_of::<Context>() as u32,
            event: event as u32,
            cmd_line: self.command_line.as_ptr(),
            engine,
            viewport,
            window,
        };
        for plugin in &self.plugins {
            plugin.notify(ABI_VERSION, &context);
        }
    }
}

fn log(message: &str) {
    eprintln!("Deus Exe: {message}");
}
