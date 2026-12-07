//! Win32 window, input and process behaviour used by the replacement exe.
//!
//! These are direct translations of the original's Win32 calls. They are
//! compiled for Windows targets only and need a real session to verify.

use std::mem::size_of;

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::System::Threading::SetProcessDEPPolicy;
use windows_sys::Win32::UI::Input::{
    RAWINPUTDEVICE, RIDEV_INPUTSINK, RIDEV_REMOVE, RegisterRawInputDevices,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetClientRect, GetSystemMetrics, GetWindowLongW, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_HIDE, SW_RESTORE, SW_SHOW,
    SWP_FRAMECHANGED, SWP_NOZORDER, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowLongW,
    SetWindowPos, ShowWindow, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderlessMode {
    None,
    CurrentMonitor,
    AllMonitors,
}

/// The Galaxy audio subsystem executes code from data pages; DEP must be off
/// for it or the game crashes at start-up.
pub fn disable_dep() -> bool {
    unsafe { SetProcessDEPPolicy(0) != 0 }
}

/// Hides a window (no taskbar button) or brings it back in front.
pub fn set_window_visible(hwnd: isize, visible: bool) {
    let hwnd = hwnd as HWND;
    if hwnd.is_null() {
        return;
    }
    unsafe {
        if visible {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        } else {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// Restyles an existing game window. Safe to call on window recreation.
pub fn make_borderless(hwnd: isize, mode: BorderlessMode) -> bool {
    let hwnd = hwnd as HWND;
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        let mut style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let (x, y, width, height) = match mode {
            BorderlessMode::None => {
                style = (style & !WS_POPUP) | WS_OVERLAPPEDWINDOW | WS_VISIBLE;
                let rect = client_bounds(hwnd);
                (
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                )
            }
            BorderlessMode::CurrentMonitor => {
                style = (style & !WS_OVERLAPPEDWINDOW) | WS_POPUP | WS_VISIBLE;
                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut info: MONITORINFO = std::mem::zeroed();
                info.cbSize = size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(monitor, &mut info as *mut _ as *mut _) == 0 {
                    return false;
                }
                let r: RECT = info.rcMonitor;
                (r.left, r.top, r.right - r.left, r.bottom - r.top)
            }
            BorderlessMode::AllMonitors => {
                style = (style & !WS_OVERLAPPEDWINDOW) | WS_POPUP | WS_VISIBLE;
                (
                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                    GetSystemMetrics(SM_CXVIRTUALSCREEN),
                    GetSystemMetrics(SM_CYVIRTUALSCREEN),
                )
            }
        };

        SetWindowLongW(hwnd, GWL_STYLE, style as i32);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            x,
            y,
            width,
            height,
            SWP_FRAMECHANGED | SWP_NOZORDER | SWP_SHOWWINDOW,
        ) != 0
    }
}

/// Mouse-only raw input. `RIDEV_INPUTSINK` keeps events flowing while the game
/// processes non-client messages; the original re-registers on window recreation.
pub fn register_raw_mouse(hwnd: isize) -> bool {
    let device = RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x02,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd as HWND,
    };
    unsafe { RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) != 0 }
}

pub fn unregister_raw_mouse(hwnd: isize) -> bool {
    let device = RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x02,
        dwFlags: RIDEV_REMOVE,
        hwndTarget: hwnd as HWND,
    };
    unsafe { RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) != 0 }
}

fn client_bounds(hwnd: HWND) -> RECT {
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    unsafe {
        let _ = GetClientRect(hwnd, &mut rect);
    }
    rect
}
