//! Replacement table for Unreal's native script functions.
//!
//! `GNatives` is an array of MSVC x86 member-function pointers: four bytes of
//! code address followed by a four-byte this-adjustor. Entries are swapped
//! under VirtualProtect and restored when the table is dropped.

#![allow(dead_code)]

use std::ffi::c_void;

use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};

use crate::ffi;

const SLOT: usize = 8;

/// `void UObject::Native(FFrame&, void* Result)`, MSVC thiscall.
pub type Native = unsafe extern "thiscall" fn(*mut c_void, *mut c_void, *mut c_void);

pub struct HookTable {
    base: *mut u8,
    saved: Vec<(usize, [u8; SLOT])>,
}

impl HookTable {
    /// # Safety
    /// `base` must point at the live `GNatives` array.
    pub unsafe fn new(base: *mut c_void) -> Self {
        Self {
            base: base.cast(),
            saved: Vec::new(),
        }
    }

    pub unsafe fn current() -> Option<Self> {
        let base = ffi::gnatives();
        (!base.is_null()).then(|| unsafe { Self::new(base) })
    }

    /// # Safety
    /// `replacement` must have the native signature and remain valid for the
    /// lifetime of the table (or until restored).
    pub unsafe fn install(&mut self, index: usize, replacement: Native) -> bool {
        let slot = unsafe { self.base.add(index * SLOT) };
        let mut original = [0u8; SLOT];
        unsafe { std::ptr::copy_nonoverlapping(slot, original.as_mut_ptr(), SLOT) };

        let mut old_protection = 0u32;
        let changed = unsafe {
            VirtualProtect(
                slot.cast(),
                SLOT,
                PAGE_EXECUTE_READWRITE,
                &mut old_protection,
            )
        } != 0;
        if !changed {
            return false;
        }

        let mut patch = [0u8; SLOT];
        let address = replacement as usize as u32;
        patch[..4].copy_from_slice(&address.to_le_bytes());
        // Second word is the this-adjustor; UObject methods use zero.
        unsafe {
            std::ptr::copy_nonoverlapping(patch.as_ptr(), slot, SLOT);
            VirtualProtect(slot.cast(), SLOT, old_protection, &mut old_protection);
        }
        self.saved.push((index, original));
        true
    }

    /// Restores every patched slot in reverse order.
    pub fn restore_all(&mut self) {
        while let Some((index, original)) = self.saved.pop() {
            let slot = unsafe { self.base.add(index * SLOT) };
            let mut old_protection = 0u32;
            unsafe {
                VirtualProtect(
                    slot.cast(),
                    SLOT,
                    PAGE_EXECUTE_READWRITE,
                    &mut old_protection,
                );
                std::ptr::copy_nonoverlapping(original.as_ptr(), slot, SLOT);
                VirtualProtect(slot.cast(), SLOT, old_protection, &mut old_protection);
            }
        }
    }
}

impl Drop for HookTable {
    fn drop(&mut self) {
        self.restore_all();
    }
}
