//! Win32-only helpers used by the replacement executable.
//!
//! This crate only builds for Windows; the Linux workspace build sees an
//! empty library. Everything here needs a real Windows session to be tested.

#![cfg(windows)]

pub mod display;
pub mod plugins;
pub mod window;

pub use display::{desktop_size, resolutions};
pub use plugins::Plugin;
pub use window::{
    BorderlessMode, disable_dep, make_borderless, register_raw_mouse, set_window_visible,
    unregister_raw_mouse,
};
