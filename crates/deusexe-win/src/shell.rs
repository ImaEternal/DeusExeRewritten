use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, S_FALSE, S_OK, WAIT_OBJECT_0};
use windows_sys::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn sysnative_powershell() -> Option<PathBuf> {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from)?;
    let ps = root.join(r"Sysnative\WindowsPowerShell\v1.0\powershell.exe");
    ps.is_file().then_some(ps)
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

fn quote_args(args: &[String]) -> String {
    args.iter()
        .map(|a| {
            if a.contains(' ') || a.contains('"') {
                format!("\"{}\"", a.replace('"', "\\\""))
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn exec_shell(exe: &Path, args: &[String], cwd: &Path, show: i32) -> Result<HANDLE, String> {
    let verb = wide(OsStr::new("open"));
    let file = wide(exe.as_os_str());
    let params = wide(OsStr::new(&quote_args(args)));
    let dir = wide(cwd.as_os_str());
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = if args.is_empty() {
        std::ptr::null()
    } else {
        params.as_ptr()
    };
    info.lpDirectory = dir.as_ptr();
    info.nShow = show;
    let com = unsafe {
        CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        )
    };
    let ok = unsafe { ShellExecuteExW(&mut info) };
    let err = if ok == 0 {
        Some(unsafe { GetLastError() })
    } else {
        None
    };
    if com == S_OK || com == S_FALSE {
        unsafe { CoUninitialize() };
    }
    if let Some(err) = err {
        return Err(format!("ShellExecuteExW failed (error {err})"));
    }
    Ok(info.hProcess)
}

/// Launches an external 64-bit engine from a 64-bit host process when running
/// under 32-bit WoW64 (avoiding 0xC000007B), falling back to ShellExecuteExW.
pub fn shell_spawn(exe: &Path, args: &[String], cwd: &Path) -> Result<(), String> {
    if let Some(ps) = sysnative_powershell() {
        let exe_q = ps_quote(&exe.display().to_string());
        let cwd_q = ps_quote(&cwd.display().to_string());
        let cmd = if args.is_empty() {
            format!("Start-Process -FilePath {exe_q} -WorkingDirectory {cwd_q}")
        } else {
            let arg_list = args
                .iter()
                .map(|a| ps_quote(a))
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "Start-Process -FilePath {exe_q} -ArgumentList @({arg_list}) -WorkingDirectory {cwd_q}"
            )
        };
        let status = std::process::Command::new(ps)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &cmd,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("failed to launch via 64-bit host: {e}"))?;
        return if status.success() {
            Ok(())
        } else {
            Err("64-bit host could not start the engine".into())
        };
    }
    let h = exec_shell(exe, args, cwd, SW_SHOWNORMAL)?;
    if !h.is_null() {
        unsafe { CloseHandle(h) };
    }
    Ok(())
}

/// Tests an external 64-bit engine; returns `Ok(None)` if it exits 0 or stays
/// alive for 1.5s, `Ok(Some(code))` on non-zero exit.
pub fn shell_test_engine(exe: &Path, cwd: &Path) -> Result<Option<u32>, String> {
    if let Some(ps) = sysnative_powershell() {
        let exe_q = ps_quote(&exe.display().to_string());
        let cwd_q = ps_quote(&cwd.display().to_string());
        let cmd = format!(
            "$p = Start-Process -FilePath {exe_q} -ArgumentList '--version' -WorkingDirectory {cwd_q} -PassThru; \
             if ($p.WaitForExit(1500)) {{ exit $p.ExitCode }} else {{ $p.Kill(); exit 0 }}"
        );
        let status = std::process::Command::new(ps)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &cmd,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("failed to test via 64-bit host: {e}"))?;
        let code = status.code().unwrap_or(1) as u32;
        return Ok((code != 0).then_some(code));
    }
    let args = vec!["--version".to_owned()];
    let h = exec_shell(exe, &args, cwd, SW_HIDE)?;
    if h.is_null() {
        return Ok(None);
    }
    let wait = unsafe { WaitForSingleObject(h, 1500) };
    if wait == WAIT_OBJECT_0 {
        let mut code: u32 = 0;
        unsafe {
            GetExitCodeProcess(h, &mut code);
            CloseHandle(h);
        }
        return Ok((code != 0).then_some(code));
    }
    unsafe {
        TerminateProcess(h, 0);
        CloseHandle(h);
    }
    Ok(None)
}
