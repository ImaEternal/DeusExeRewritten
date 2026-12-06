//! Enumerates real display modes through Win32.

use std::mem::size_of;

use windows_sys::Win32::Graphics::Gdi::{DEVMODEW, EnumDisplaySettingsW};

/// The size the desktop is running at right now.
pub fn desktop_size() -> Option<(u32, u32)> {
    let mut device: DEVMODEW = unsafe { std::mem::zeroed() };
    device.dmSize = size_of::<DEVMODEW>() as u16;
    // ENUM_CURRENT_SETTINGS
    let ok = unsafe { EnumDisplaySettingsW(std::ptr::null(), 0xFFFF_FFFF, &mut device) };
    (ok != 0 && device.dmPelsWidth > 0).then_some((device.dmPelsWidth, device.dmPelsHeight))
}

/// Unique 32-bit modes, smallest first. Duplicates come from the same mode
/// being repeated per refresh rate.
pub fn resolutions() -> Vec<(u32, u32)> {
    let mut modes = Vec::new();
    let mut index = 0;
    loop {
        let mut device: DEVMODEW = unsafe { std::mem::zeroed() };
        device.dmSize = size_of::<DEVMODEW>() as u16;
        let ok = unsafe { EnumDisplaySettingsW(std::ptr::null(), index, &mut device) };
        if ok == 0 {
            break;
        }
        index += 1;
        if device.dmBitsPerPel == 32 && device.dmPelsWidth > 0 && device.dmPelsHeight > 0 {
            let mode = (device.dmPelsWidth, device.dmPelsHeight);
            if !modes.contains(&mode) {
                modes.push(mode);
            }
        }
        if index > 10_000 {
            break;
        }
    }
    modes.sort_by_key(|(width, height)| (*width, *height));
    modes
}
