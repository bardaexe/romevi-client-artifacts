// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional versioned input hook for a framework that draws over the game
//! itself (through `larp_gpu::present_hook`). The layer gives it the keys,
//! the mouse and the wheel before anyone else in each poll; it says whether
//! it took the keyboard and the mouse. What it draws and why stay in the
//! external DLL.
//!
//! Export `romevi_input_v1`, called on each input poll:
//!
//! ```c
//! uint32_t romevi_input_v1(const Input* input);
//! ```
//!
//! The result says who has the input: bit 0 the framework has the keyboard
//! (the title gets no keys or pad), bit 1 it has the mouse (the title's
//! camera rests and the cursor shows). `input.flags`: bit 0 the layer's own
//! menu is open, bit 1 the window is not in front; with either the
//! framework should take nothing.
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, AtomicI32, Ordering},
};
#[repr(C)]
pub(crate) struct Input {
    pub size: u32,
    pub version: u32,
    pub keys: *const u32,
    pub count: usize,
    /// Bit 0: the layer's own menu is open; bit 1: the window is not in front.
    pub flags: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub wheel: i32,
    pub dpi: u32,
}
// The ABI: 56 bytes, whatever changes around it.
const _: () = assert!(std::mem::size_of::<Input>() == 56);
pub(crate) type Callback = unsafe extern "C" fn(*const Input) -> u32;
static CALLBACK: OnceLock<Callback> = OnceLock::new();
static WHEEL: AtomicI32 = AtomicI32::new(0);
static KEYS: AtomicBool = AtomicBool::new(false);
static POINTER: AtomicBool = AtomicBool::new(false);
pub(crate) fn install(callback: Callback) -> Result<(), String> {
    CALLBACK
        .set(callback)
        .map_err(|_| "Framework input hook already registered".into())
}
pub fn active() -> bool {
    CALLBACK.get().is_some()
}
/// The framework has the keyboard: the title gets no keys.
pub fn capturing() -> bool {
    KEYS.load(Ordering::Acquire)
}
/// The framework has the mouse.
pub fn pointer_capturing() -> bool {
    POINTER.load(Ordering::Acquire)
}
pub(super) fn wheel(delta: i16) {
    let _ = WHEEL.fetch_update(Ordering::AcqRel, Ordering::Acquire, |value| {
        Some(value.saturating_add(i32::from(delta)).clamp(-2400, 2400))
    });
}
/// Who has the input after a call that returned `result`: the keyboard
/// (bit 0) and the mouse (bit 1); other bits are not taken.
fn policy(result: u32) -> (bool, bool) {
    (result & 1 != 0, result & 2 != 0)
}
/// One poll: the keys held (virtual key, with the character above bit 8)
/// and whether the layer's own menu is open. True while the framework has
/// the keyboard.
pub fn input(keys: &[u32], blocked: bool) -> bool {
    let Some(callback) = CALLBACK.get() else {
        return false;
    };
    let mut keys = super::ui::keyboard::encode(keys);
    let mut flags = u32::from(blocked);
    let mut pointer = (-1, -1, 0, 0);
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::ScreenToClient,
        System::Threading::GetCurrentProcessId,
        UI::{
            Input::KeyboardAndMouse::GetAsyncKeyState,
            WindowsAndMessaging::{
                GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId,
            },
        },
    };
    // SAFETY: user32 writes initialized local structures. Only the foreground
    // window belonging to this process may provide the framework's mouse.
    unsafe {
        let window = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        if pid != GetCurrentProcessId() {
            flags |= 2;
        } else {
            let mut point = POINT { x: 0, y: 0 };
            let mut rect = RECT::default();
            if pointer_capturing() {
                for button in [1, 2, 4] {
                    if GetAsyncKeyState(button) < 0 {
                        keys.push(button as u32);
                    }
                }
            }
            if GetCursorPos(&mut point) != 0
                && ScreenToClient(window, &mut point) != 0
                && GetClientRect(window, &mut rect) != 0
            {
                pointer = (
                    point.x,
                    point.y,
                    rect.right.max(0) as u32,
                    rect.bottom.max(0) as u32,
                );
            }
        }
    }
    let input = Input {
        size: std::mem::size_of::<Input>() as u32,
        version: 1,
        keys: keys.as_ptr(),
        count: keys.len(),
        flags,
        x: pointer.0,
        y: pointer.1,
        width: pointer.2,
        height: pointer.3,
        wheel: WHEEL.swap(0, Ordering::AcqRel),
        dpi: larp_gpu::overlay::ui_dpi(),
    };
    // SAFETY: retained versioned DLL function, borrowed input for one
    // synchronous call. The module must not retain these pointers.
    let result = unsafe { callback(&input) };
    let (keys, pointer) = policy(result);
    KEYS.store(keys, Ordering::Release);
    POINTER.store(pointer, Ordering::Release);
    keys
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_framework_holds_what_it_says_and_no_more() {
        assert_eq!(policy(0), (false, false));
        assert_eq!(policy(1), (true, false));
        assert_eq!(policy(2), (false, true));
        assert_eq!(policy(3), (true, true));
        // Unknown bits are not taken as either.
        assert_eq!(policy(!3), (false, false));
    }
}
