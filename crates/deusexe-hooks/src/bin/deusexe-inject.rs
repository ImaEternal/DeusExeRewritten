//! Minimal 32-bit helper that loads `deusexe_hooks.dll` into a running 32-bit `DeusEx.exe`.

#[cfg(all(windows, target_arch = "x86"))]
fn main() {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx,
    };
    use windows_sys::Win32::System::Threading::{
        CreateRemoteThread, INFINITE, OpenProcess, PROCESS_CREATE_THREAD, PROCESS_QUERY_INFORMATION,
        PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE, WaitForSingleObject,
    };

    let mut args = std::env::args_os().skip(1);
    let Some(pid_arg) = args.next().and_then(|s| s.to_str().and_then(|v| v.parse::<u32>().ok())) else {
        std::process::exit(2);
    };
    let Some(dll_arg) = args.next() else {
        std::process::exit(2);
    };
    let mut wide: Vec<u16> = dll_arg.encode_wide().collect();
    wide.push(0);
    let byte_len = wide.len() * 2;

    unsafe {
        let proc = OpenProcess(
            PROCESS_CREATE_THREAD
                | PROCESS_QUERY_INFORMATION
                | PROCESS_VM_OPERATION
                | PROCESS_VM_WRITE
                | PROCESS_VM_READ,
            0,
            pid_arg,
        );
        if proc.is_null() {
            std::process::exit(1);
        }
        let remote = VirtualAllocEx(proc, std::ptr::null(), byte_len, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        if remote.is_null() {
            CloseHandle(proc);
            std::process::exit(1);
        }
        let ok = WriteProcessMemory(proc, remote, wide.as_ptr().cast(), byte_len, std::ptr::null_mut());
        let k32 = GetModuleHandleA(b"kernel32.dll\0".as_ptr());
        let load_lib = GetProcAddress(k32, b"LoadLibraryW\0".as_ptr());
        if ok != 0 && let Some(ll) = load_lib {
            let start: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32 =
                std::mem::transmute(ll);
            let th = CreateRemoteThread(proc, std::ptr::null(), 0, Some(start), remote, 0, std::ptr::null_mut());
            if !th.is_null() {
                WaitForSingleObject(th, INFINITE);
                CloseHandle(th);
            }
        }
        VirtualFreeEx(proc, remote, 0, MEM_RELEASE);
        CloseHandle(proc);
    }
}

#[cfg(not(all(windows, target_arch = "x86")))]
fn main() {
    eprintln!("deusexe-inject is 32-bit Windows only.");
}
