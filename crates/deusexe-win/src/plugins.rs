//! Loads plugin DLLs with the same rules as `CPluginManager`.

use std::path::Path;

use deusexe_plugin::{Context, EntryFn};
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW,
};

pub struct Plugin {
    entry: Option<EntryFn>,
}

impl Plugin {
    /// `LOAD_WITH_ALTERED_SEARCH_PATH` makes a plugin's own dependencies
    /// resolve from its folder, as the original requires.
    pub fn load(path: &Path) -> Result<Self, String> {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let module = unsafe {
            LoadLibraryExW(
                wide.as_ptr(),
                std::ptr::null_mut(),
                LOAD_WITH_ALTERED_SEARCH_PATH,
            )
        };
        if module.is_null() {
            return Err(format!(
                "LoadLibraryEx failed for '{}' (error {})",
                path.display(),
                unsafe { GetLastError() }
            ));
        }

        let name = b"DeusExePluginMain\0";
        let entry = unsafe { GetProcAddress(module, name.as_ptr()) }.map(|proc| {
            // The loader only hands out the address; the ABI is defined by
            // DeusExePlugin.h, not by the import table.
            unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, EntryFn>(proc) }
        });

        // Deliberately no FreeLibrary: a plugin lives as long as the process.
        // Freeing it at shutdown can run static destructors after engine
        // objects are gone; process exit unloads it safely.
        Ok(Self { entry })
    }

    pub fn has_entrypoint(&self) -> bool {
        self.entry.is_some()
    }

    /// Plugins without an entry point are still loaded so `DllMain` can work,
    /// but they never receive events.
    pub fn notify(&self, abi_version: u32, context: &Context) {
        if let Some(entry) = self.entry {
            unsafe { entry(abi_version, context) }
        }
    }
}
