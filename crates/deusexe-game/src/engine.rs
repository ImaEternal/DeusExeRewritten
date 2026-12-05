//! Thin wrapper around `appInit`/`appExit`.
//!
//! `appInit` takes live engine device objects (malloc, log, error, feedback,
//! file manager) and a config-cache factory. Constructing those objects is the
//! remaining piece of the engine port; until then callers must supply them.

use std::ffi::c_void;

use crate::ffi;

pub struct Devices {
    pub malloc: *mut c_void,
    pub log: *mut c_void,
    pub error: *mut c_void,
    pub feedback: *mut c_void,
    pub file_manager: *mut c_void,
    pub config_factory: ffi::ConfigFactory,
}

/// # Safety
/// Every pointer must reference a live engine object for the duration of the
/// call, and both wide strings must be null terminated.
pub unsafe fn init(package: &[u16], command_line: &[u16], devices: &Devices) {
    unsafe {
        ffi::app_init(
            package.as_ptr(),
            command_line.as_ptr(),
            devices.malloc,
            devices.log,
            devices.error,
            devices.feedback,
            devices.file_manager,
            devices.config_factory,
            1,
        );
    }
}

/// # Safety
/// Must only run after `appInit` succeeded.
pub unsafe fn shutdown() {
    unsafe {
        if !ffi::critical_error() {
            ffi::app_pre_exit();
        }
        ffi::app_exit();
        ffi::GISSTARTED = 0;
    }
}

/// Builds the engine device objects. Not implemented yet: the classes are
/// C++ objects with vtables, so they cannot be replaced by zeroed memory.
pub fn devices() -> Option<Devices> {
    None
}
