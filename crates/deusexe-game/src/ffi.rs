//! Import-lib bindings for the shipped Unreal Engine DLLs.
//!
//! Names are the MSVC-mangled symbols from `Games/DeusEx/*/Lib/*.lib`.
//! The engine owns these objects; nothing here may allocate or free them.

#![allow(non_upper_case_globals, dead_code)]

use std::ffi::c_void;

pub type ConfigFactory = unsafe extern "C" fn() -> *mut c_void;

#[link(name = "Core")]
unsafe extern "C" {
    /// `void appInit(const TCHAR*, const TCHAR*, FMalloc*, FOutputDevice*,
    /// FOutputDeviceError*, FFeedbackContext*, FFileManager*,
    /// FConfigCache* (*)(), UBOOL)`
    #[link_name = "?appInit@@YAXPBG0PAVFMalloc@@PAVFOutputDevice@@PAVFOutputDeviceError@@PAVFFeedbackContext@@PAVFFileManager@@P6APAVFConfigCache@@XZH@Z"]
    pub fn app_init(
        package: *const u16,
        command_line: *const u16,
        malloc: *mut c_void,
        log: *mut c_void,
        error: *mut c_void,
        feedback: *mut c_void,
        file_manager: *mut c_void,
        config_factory: ConfigFactory,
        no_console: i32,
    );

    #[link_name = "?appPreExit@@YAXXZ"]
    pub fn app_pre_exit();

    #[link_name = "?appExit@@YAXXZ"]
    pub fn app_exit();
}

#[link(name = "Core")]
unsafe extern "C" {
    #[link_name = "__imp_?GConfig@@3PAVFConfigCache@@A"]
    pub static mut GCONFIG: *mut c_void;
    #[link_name = "__imp_?GLog@@3PAVFOutputDevice@@A"]
    pub static mut GLOG: *mut c_void;
    #[link_name = "__imp_?GError@@3PAVFOutputDeviceError@@A"]
    pub static mut GERROR: *mut c_void;
    #[link_name = "__imp_?GFileManager@@3PAVFFileManager@@A"]
    pub static mut GFILEMANAGER: *mut c_void;
    #[link_name = "__imp_?GMalloc@@3PAVFMalloc@@A"]
    pub static mut GMALLOC: *mut c_void;
    /// Array of MSVC member-function pointers; opaque on purpose.
    #[link_name = "__imp_?GNatives@@3PAP8UObject@@AEXAAUFFrame@@QAX@ZA"]
    pub static mut GNATIVES: *mut c_void;
    #[link_name = "__imp_?GIsCriticalError@@3HA"]
    pub static mut GISCRITICALERROR: i32;
    #[link_name = "__imp_?GIsRequestingExit@@3HA"]
    pub static mut GISREQUESTINGEXIT: i32;
    #[link_name = "__imp_?GIsStarted@@3HA"]
    pub static mut GISSTARTED: i32;
    #[link_name = "__imp_?GIsServer@@3HA"]
    pub static mut GISSERVER: i32;
    #[link_name = "__imp_?GIsClient@@3HA"]
    pub static mut GISCLIENT: i32;
}

pub fn config() -> *mut c_void {
    unsafe { GCONFIG }
}

pub fn log() -> *mut c_void {
    unsafe { GLOG }
}

pub fn file_manager() -> *mut c_void {
    unsafe { GFILEMANAGER }
}

/// Base of the native function table; entries are 8-byte MSVC member pointers.
pub fn gnatives() -> *mut c_void {
    unsafe { GNATIVES }
}

pub fn critical_error() -> bool {
    unsafe { GISCRITICALERROR != 0 }
}
