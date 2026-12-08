#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod crash;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod ffi;
#[cfg(all(windows, target_arch = "x86"))]
mod hooks;
#[cfg(windows)]
mod plugins;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--play") {
        std::process::exit(app::win_main(
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
            0,
        ));
    }
    std::process::exit(deusexe_launcher::run_ui());
}

/// Exported for hosts that link the binary directly instead of using the CRT
/// entry point. The normal Rust `main` above remains the process entry.
#[cfg(windows)]
#[unsafe(no_mangle)]
pub extern "system" fn WinMain(
    instance: *mut std::ffi::c_void,
    previous: *mut std::ffi::c_void,
    command_line: *const u8,
    show: i32,
) -> i32 {
    app::win_main(instance, previous, command_line, show)
}

#[cfg(not(windows))]
fn main() {
    eprintln!("deusexe-game only runs on Windows.");
}
