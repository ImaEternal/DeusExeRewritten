//! Replacement executable bootstrap.
//!
//! Order matches the C++ `WinMain`: crash filter, DEP, plugin load, config,
//! `appInit`, then the engine-owned launcher. The engine device objects are
//! still missing, so this refuses to call `appInit` with null objects.

use std::ffi::c_void;

use deusexe_core::cli::Options;
use deusexe_plugin::Event;
use deusexe_win::disable_dep;

use crate::{crash, engine, plugins};

pub fn run() -> i32 {
    let exe = std::env::current_exe().unwrap_or_else(|_| "DeusEx.exe".into());
    let system_dir = exe
        .parent()
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| ".".into());

    crash::install(
        system_dir.join("DeusExe-crash.log"),
        Some(system_dir.join("DeusEx.log")),
    );
    let dep_disabled = disable_dep();

    let args: Vec<String> = std::env::args().skip(1).filter(|a| a != "--play").collect();
    let mut options = Options::parse(args.clone());
    options.apply_environment(
        std::env::var_os(deusexe_core::cli::ENV_LOCAL_DATA),
        std::env::var_os(deusexe_core::cli::ENV_GAME_NAME),
    );

    let command_line = args.join(" ");
    let plugins = plugins::PluginManager::load(&system_dir, "DeusExe", &command_line);
    plugins.dispatch(
        Event::PreAppInit,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
    );

    let exit_code = match engine::devices() {
        Some(devices) => unsafe {
            let pkg_name = exe
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("DeusEx");
            let mut package: Vec<u16> = pkg_name.encode_utf16().collect();
            package.push(0);
            let mut wide: Vec<u16> = command_line.encode_utf16().collect();
            wide.push(0);
            engine::init(&package, &wide, &devices);
            plugins.dispatch(
                Event::PostAppInit,
                ffi::config(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            #[cfg(deusex_shim)]
            let code = crate::engine::shim::run_game();
            #[cfg(not(deusex_shim))]
            let code = 0;
            engine::shutdown();
            code
        },
        None => {
            let mut message = String::new();
            message.push_str("Deus Exe: engine device objects are not constructed yet.\n");
            message.push_str(&format!("DEP disabled: {dep_disabled}\n"));
            message.push_str(&format!("plugins loaded: {}\n", plugins.len()));
            message.push_str(&format!("game name: '{}'\n", options.game_name));
            message.push_str(&format!("local data: {}\n", options.local_data));
            let _ = std::fs::write(system_dir.join("DeusExe-boot.log"), message);
            1
        }
    };

    plugins.dispatch(
        Event::Shutdown,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
    );
    exit_code
}

use crate::ffi;

pub fn win_main(
    _instance: *mut c_void,
    _previous: *mut c_void,
    _cmd: *const u8,
    _show: i32,
) -> i32 {
    run()
}
