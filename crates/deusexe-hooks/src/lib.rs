//! Runtime hook DLL for stock `DeusEx.exe` (`Extension.dll`), implementing
//! `[DeusExe] GUIScalingFix` without replacing `DeusEx.exe`.

#[cfg(all(windows, target_arch = "x86"))]
mod x86 {
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicI32, Ordering};

    use deusexe_core::ini::Ini;
    use deusexe_core::settings::{PROJECT, clamp_gui_scale};
    use windows_sys::Win32::Foundation::{BOOL, HINSTANCE, TRUE};
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleA, GetProcAddress,
    };
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualProtect,
    };
    use windows_sys::Win32::System::Threading::CreateThread;

    type ResizeRootFn = unsafe extern "thiscall" fn(*mut u8, *mut u8);
    type ConfigureChildFn = unsafe extern "thiscall" fn(*mut u8, f32, f32, f32, f32);

    static GUI_SCALE: AtomicI32 = AtomicI32::new(0);
    static mut ORIG_RESIZE_ROOT: Option<ResizeRootFn> = None;
    static mut CONFIGURE_CHILD: Option<ConfigureChildFn> = None;

    fn read_gui_scale() -> i32 {
        let mut buf = [0u16; 1024];
        let len = unsafe { GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) };
        if len == 0 {
            return 0;
        }
        let exe = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
        let Some(dir) = exe.parent() else {
            return 0;
        };
        let ini_path = dir.join("DeusEx.ini");
        let Ok(bytes) = std::fs::read(ini_path) else {
            return 0;
        };
        let ini = Ini::parse_bytes(&bytes);
        match ini.get_int(PROJECT, "GUIScalingFix") {
            Some(v) if v >= 1 => clamp_gui_scale(v) as i32,
            _ => 0,
        }
    }

    unsafe extern "thiscall" fn hooked_resize_root(this: *mut u8, canvas: *mut u8) {
        unsafe {
            if let Some(orig) = ORIG_RESIZE_ROOT {
                orig(this, canvas);
            }
            let scale = GUI_SCALE.load(Ordering::Relaxed);
            if scale < 1 || this.is_null() || canvas.is_null() {
                return;
            }
            let clip_x = *(canvas.add(0x3C) as *const f32);
            let clip_y = *(canvas.add(0x40) as *const f32);
            if clip_x <= 0.0 || clip_y <= 0.0 {
                return;
            }
            let s = scale as f32;
            let virt_w = (clip_x / s).max(1.0);
            let virt_h = (clip_y / s).max(1.0);
            *(this.add(0x730) as *mut i32) = scale;
            *(this.add(0x734) as *mut i32) = scale;
            *(this.add(0x9C) as *mut f32) = virt_w;
            *(this.add(0xA0) as *mut f32) = virt_h;
            if let Some(cfg) = CONFIGURE_CHILD {
                cfg(this, 0.0, 0.0, virt_w, virt_h);
            }
        }
    }

    unsafe fn install_hooks() -> bool {
        let ext = unsafe { GetModuleHandleA(b"Extension.dll\0".as_ptr()) };
        if ext.is_null() {
            return false;
        }
        let resize = unsafe { GetProcAddress(ext, b"?ResizeRoot@XRootWindow@@QAEXPAVUCanvas@@@Z\0".as_ptr()) };
        let cfg = unsafe { GetProcAddress(ext, b"?ConfigureChild@XWindow@@QAEXMMMM@Z\0".as_ptr()) };
        let (Some(resize_fn), Some(cfg_fn)) = (resize, cfg) else {
            return false;
        };
        let target = resize_fn as *mut u8;
        // Standard 1112fm MSVC prologue: `push ebp; mov ebp, esp; push -1` (5 bytes exact).
        let prologue = unsafe { std::slice::from_raw_parts(target, 5) };
        if prologue != [0x55, 0x8B, 0xEC, 0x6A, 0xFF] {
            return false;
        }

        let tramp = unsafe {
            VirtualAlloc(std::ptr::null(), 16, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE)
        } as *mut u8;
        if tramp.is_null() {
            return false;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(target, tramp, 5);
            *tramp.add(5) = 0xE9;
            let back_rel = (target.add(5) as isize) - (tramp.add(10) as isize);
            (tramp.add(6) as *mut i32).write_unaligned(back_rel as i32);

            ORIG_RESIZE_ROOT = Some(std::mem::transmute::<*mut u8, ResizeRootFn>(tramp));
            CONFIGURE_CHILD = Some(std::mem::transmute::<*const c_void, ConfigureChildFn>(
                cfg_fn as *const c_void,
            ));

            let mut old_prot = 0u32;
            if VirtualProtect(target.cast(), 5, PAGE_EXECUTE_READWRITE, &mut old_prot) == 0 {
                return false;
            }
            *target = 0xE9;
            let hook_rel = (hooked_resize_root as *const () as isize) - (target.add(5) as isize);
            (target.add(1) as *mut i32).write_unaligned(hook_rel as i32);
            VirtualProtect(target.cast(), 5, old_prot, &mut old_prot);
        }
        true
    }

    unsafe extern "system" fn init_thread(_param: *mut c_void) -> u32 {
        let scale = read_gui_scale();
        if scale < 1 {
            return 0;
        }
        GUI_SCALE.store(scale, Ordering::Relaxed);
        for _ in 0..100 {
            if unsafe { install_hooks() } {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        0
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn DllMain(
        _module: HINSTANCE,
        reason: u32,
        _reserved: *mut c_void,
    ) -> BOOL {
        if reason == 1 {
            unsafe {
                CreateThread(std::ptr::null(), 0, Some(init_thread), std::ptr::null_mut(), 0, std::ptr::null_mut());
            }
        }
        TRUE
    }
}
