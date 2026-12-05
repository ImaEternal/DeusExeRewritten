//! Minimal unhandled-exception reporter.
//!
//! The full C++ reporter also walks the script call stack and snapshots the
//! engine log. This entry point records the fault code/address and leaves a
//! place for that context to be added once the engine devices exist.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;

use windows_sys::Win32::System::Diagnostics::Debug::{
    EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, SetUnhandledExceptionFilter,
};

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

pub fn install(log_path: PathBuf) {
    let _ = LOG_PATH.set(log_path);
    unsafe {
        SetUnhandledExceptionFilter(Some(filter));
    }
}

unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
    if info.is_null() {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    let record = unsafe { (*info).ExceptionRecord };
    if record.is_null() {
        return EXCEPTION_CONTINUE_SEARCH;
    }

    let code = unsafe { (*record).ExceptionCode };
    let address = unsafe { (*record).ExceptionAddress };
    let flags = unsafe { (*record).ExceptionFlags };
    let mut text = String::new();
    let _ = writeln!(text, "Deus Exe: unhandled exception");
    let _ = writeln!(
        text,
        "code=0x{code:08X} address={address:p} flags=0x{flags:08X}"
    );

    if let Some(path) = LOG_PATH.get() {
        let _ = std::fs::write(path, text);
    }
    EXCEPTION_CONTINUE_SEARCH
}
