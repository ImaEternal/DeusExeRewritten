//! Minimal unhandled-exception reporter.
//!
//! The full C++ reporter also walks the script call stack and snapshots the
//! engine log. This entry point records the fault code/address and leaves a
//! place for that context to be added once the engine devices exist.

use std::ffi::c_void;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use deusexe_core::crashfmt;
use windows_sys::Win32::System::Diagnostics::Debug::{
    EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, SetUnhandledExceptionFilter,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
static ENGINE_LOG: OnceLock<PathBuf> = OnceLock::new();

pub fn install(log_path: PathBuf, engine_log: Option<PathBuf>) {
    let _ = LOG_PATH.set(log_path);
    if let Some(path) = engine_log {
        let _ = ENGINE_LOG.set(path);
    }
    unsafe {
        SetUnhandledExceptionFilter(Some(filter));
    }
}

fn module_for(address: *mut c_void) -> (String, usize) {
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let queried = unsafe {
        VirtualQuery(
            address.cast(),
            &mut info,
            std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    if queried == 0 || info.AllocationBase.is_null() {
        return ("<unknown>".into(), address as usize);
    }
    let mut buffer = [0u16; 260];
    let length = unsafe { GetModuleFileNameW(info.AllocationBase, buffer.as_mut_ptr(), 260) };
    let name = if length == 0 {
        "<unknown>".to_owned()
    } else {
        String::from_utf16_lossy(&buffer[..length as usize])
    };
    (name, address as usize - info.AllocationBase as usize)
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
    let thread = unsafe { GetCurrentThreadId() };
    let (module, offset) = module_for(address.cast());
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut text = String::new();
    let _ = writeln!(text, "Deus Exe: unhandled exception");
    let _ = writeln!(text, "time={}", crashfmt::timestamp(seconds));
    let _ = writeln!(text, "thread={thread}");
    let _ = writeln!(text, "code=0x{code:08X} flags=0x{flags:08X}");
    let _ = writeln!(
        text,
        "address=0x{:X} {module}+0x{offset:X}",
        address as usize
    );

    if let Some(path) = ENGINE_LOG.get() {
        let tail = crashfmt::tail(path, 16 * 1024);
        if !tail.is_empty() {
            let _ = writeln!(text, "--- engine log tail ---");
            text.push_str(&tail);
        }
    }

    if let Some(path) = LOG_PATH.get() {
        let _ = std::fs::write(path, text);
    }
    EXCEPTION_CONTINUE_SEARCH
}
