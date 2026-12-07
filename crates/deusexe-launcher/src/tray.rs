//! While the game runs the launcher hides in the Windows tray, and comes back
//! when the game closes or the tray icon is clicked. Other systems keep the
//! window where it is.

#[cfg(windows)]
mod imp {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

    static HWND: AtomicIsize = AtomicIsize::new(0);
    static HIDDEN: AtomicBool = AtomicBool::new(false);
    static CTX: OnceLock<eframe::egui::Context> = OnceLock::new();

    pub(crate) struct Tray(#[allow(dead_code)] tray_icon::TrayIcon);

    /// Remembers the launcher window so any thread can show or hide it.
    pub(crate) fn remember_window(cc: &eframe::CreationContext<'_>) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(handle) = cc.window_handle()
            && let RawWindowHandle::Win32(win) = handle.as_raw()
        {
            HWND.store(win.hwnd.get(), Ordering::SeqCst);
        }
        let _ = CTX.set(cc.egui_ctx.clone());
    }

    /// Hides the window and puts an icon in the tray; the window is only
    /// hidden if the icon was made, so it can never be lost.
    pub(crate) fn hide() -> Option<Tray> {
        let hwnd = HWND.load(Ordering::SeqCst);
        if hwnd == 0 {
            return None;
        }
        let png = image::load_from_memory(crate::ICON).ok()?.to_rgba8();
        let (w, h) = png.dimensions();
        let icon = tray_icon::Icon::from_rgba(png.into_raw(), w, h).ok()?;
        let tray = tray_icon::TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip("Deus Exe - click to open")
            .build()
            .ok()?;
        tray_icon::TrayIconEvent::set_event_handler(Some(|event| {
            if matches!(
                event,
                tray_icon::TrayIconEvent::Click { .. }
                    | tray_icon::TrayIconEvent::DoubleClick { .. }
            ) {
                show();
            }
        }));
        HIDDEN.store(true, Ordering::SeqCst);
        deusexe_win::set_window_visible(hwnd, false);
        Some(Tray(tray))
    }

    /// Brings the window back; safe to call from any thread.
    pub(crate) fn show() {
        if HIDDEN.swap(false, Ordering::SeqCst) {
            deusexe_win::set_window_visible(HWND.load(Ordering::SeqCst), true);
            if let Some(ctx) = CTX.get() {
                ctx.request_repaint();
            }
        }
    }

    /// Removes the tray icon once the window is back. Called every frame.
    pub(crate) fn reap(tray: &mut Option<Tray>) {
        if tray.is_some() && !HIDDEN.load(Ordering::SeqCst) {
            *tray = None;
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub(crate) struct Tray;
    pub(crate) fn remember_window(_: &eframe::CreationContext<'_>) {}
    pub(crate) fn hide() -> Option<Tray> {
        None
    }
    pub(crate) fn show() {}
    pub(crate) fn reap(_: &mut Option<Tray>) {}
}

pub(crate) use imp::*;

/// Steam and `cmd start` only hand the game to something else and exit, so
/// the launcher stays visible for those.
pub(crate) fn is_game_process(program: &std::path::Path) -> bool {
    let name = program
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    !matches!(name.as_str(), "steam" | "cmd")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn only_a_real_game_process_hides_the_launcher() {
        assert!(is_game_process(Path::new("C:/Deus Ex/System/DeusEx.exe")));
        assert!(is_game_process(Path::new("C:/Deus Ex/System/TNM.exe")));
        assert!(!is_game_process(Path::new("C:/Steam/steam.exe")));
        assert!(!is_game_process(Path::new("cmd")));
    }
}
