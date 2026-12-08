#![allow(dead_code)]
//! Thin wrapper around `appInit`/`appExit`.
//!
//! `appInit` takes live engine device objects (malloc, log, error, feedback,
//! file manager) and a config-cache factory. Constructing those objects is the
//! remaining piece of the engine port; until then callers must supply them.

use std::ffi::c_void;

use crate::ffi;
use deusexe_core::frame::{FrameLimiter, effective_fps};

pub struct Devices {
    pub malloc: *mut c_void,
    pub log: *mut c_void,
    pub error: *mut c_void,
    pub feedback: *mut c_void,
    pub file_manager: *mut c_void,
    pub config_factory: ffi::ConfigFactory,
    raw: *mut c_void,
}

impl Drop for Devices {
    fn drop(&mut self) {
        #[cfg(deusex_shim)]
        if !self.raw.is_null() {
            unsafe { shim::destroy(self.raw as *mut shim::RawDevices) };
        }
    }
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

pub struct FramePacer {
    limiter: FrameLimiter,
}

impl FramePacer {
    pub fn new(user_fps: i32, engine_max_tick: f32) -> Self {
        Self {
            limiter: FrameLimiter::new(effective_fps(user_fps, engine_max_tick)),
        }
    }

    pub fn wait(&mut self) {
        self.limiter.wait();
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

#[cfg(deusex_shim)]
pub mod shim {
    use super::ffi;
    use std::ffi::c_void;

    #[repr(C)]
    pub struct RawDevices {
        pub malloc: *mut c_void,
        pub log: *mut c_void,
        pub error: *mut c_void,
        pub feedback: *mut c_void,
        pub files: *mut c_void,
        pub config_factory: ffi::ConfigFactory,
    }

    unsafe extern "C" {
        pub fn DeusExeCreateDevices() -> *mut RawDevices;
        pub fn DeusExeDestroyDevices(devices: *mut RawDevices);
        pub fn DeusExeRunGame() -> i32;
    }

    pub fn run_game() -> i32 {
        unsafe { DeusExeRunGame() }
    }

    pub unsafe fn destroy(devices: *mut RawDevices) {
        unsafe { DeusExeDestroyDevices(devices) };
    }
}

/// Builds the engine device objects through the small C++ shim. Without the
/// game headers at build time this returns `None` and the executable refuses
/// to call `appInit` with null objects.
pub fn devices() -> Option<Devices> {
    #[cfg(deusex_shim)]
    {
        let raw = unsafe { shim::DeusExeCreateDevices() };
        if raw.is_null() {
            return None;
        }
        let devices = unsafe { &*raw };
        return Some(Devices {
            malloc: devices.malloc,
            log: devices.log,
            error: devices.error,
            feedback: devices.feedback,
            file_manager: devices.files,
            config_factory: devices.config_factory,
            raw: raw as *mut c_void,
        });
    }
    #[cfg(not(deusex_shim))]
    {
        None
    }
}
