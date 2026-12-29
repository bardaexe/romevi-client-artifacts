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
//! camera rests and the cursor shows; with bit 1 alone the title keeps the
//! keys and the pad, `mnk::pointer_only`). Bits 8 to 15 are the cursor's shape
//! while it has the mouse ([`cursor`]); other bits are not taken.
//! `input.flags`: bit 0 the layer's own menu is open, bit 1 the window is not
//! in front; with either the framework should take nothing.
//!
//! The pad's buttons and sticks come last ([`Pad`]): a framework that knows
//! only the 56 bytes before them reads those, by `input.size`.
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering},
};
/// The host's pads, joined: the buttons as the title's gamepad has them, the
/// sticks from -1 to 1 (up and right positive).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub buttons: u32,
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
    pub spare: u32,
}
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
    pub spare: u32,
    pub pad: Pad,
}
// The ABI: 56 bytes, whatever changes around it, then the pad's 24.
const _: () = assert!(std::mem::offset_of!(Input, pad) == 56);
const _: () = assert!(std::mem::size_of::<Input>() == 80);
pub(crate) type Callback = unsafe extern "C" fn(*const Input) -> u32;
static CALLBACK: OnceLock<Callback> = OnceLock::new();
static WHEEL: AtomicI32 = AtomicI32::new(0);
static KEYS: AtomicBool = AtomicBool::new(false);
static POINTER: AtomicBool = AtomicBool::new(false);
static CURSOR: AtomicU32 = AtomicU32::new(0);
/// Where the cursor's shape is in the result, and its bits.
const CURSOR_SHIFT: u32 = 8;
const CURSOR_BITS: u32 = 0xff;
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
/// The system's cursor for the shape the framework asked for: the arrow for
/// 0, for one this layer does not know, and for a framework that says none.
pub fn cursor() -> windows_sys::core::PCWSTR {
    shape(CURSOR.load(Ordering::Acquire))
}
fn shape(number: u32) -> windows_sys::core::PCWSTR {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_NO, IDC_SIZEALL, IDC_SIZENS, IDC_SIZEWE,
    };
    match number {
        1 => IDC_HAND,
        2 => IDC_IBEAM,
        3 => IDC_SIZEALL,
        4 => IDC_SIZEWE,
        5 => IDC_SIZENS,
        6 => IDC_NO,
        _ => IDC_ARROW,
    }
}
pub(super) fn wheel(delta: i16) {
    let _ = WHEEL.fetch_update(Ordering::AcqRel, Ordering::Acquire, |value| {
        Some(value.saturating_add(i32::from(delta)).clamp(-2400, 2400))
    });
}
/// Who has the input after a call that returned `result`: the keyboard
/// (bit 0) and the mouse (bit 1), and the cursor's shape; other bits are not
/// taken.
fn policy(result: u32) -> (bool, bool, u32) {
    (
        result & 1 != 0,
        result & 2 != 0,
        (result >> CURSOR_SHIFT) & CURSOR_BITS,
    )
}
/// One poll: the keys held (virtual key, with the character above bit 8),
/// the pad, and whether the layer's own menu is open. True while the
/// framework has the keyboard.
pub fn input(keys: &[u32], pad: Pad, blocked: bool) -> bool {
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
        dpi: larp_gpu::overlay::external::ui_dpi(),
        spare: 0,
        pad,
    };
    // SAFETY: retained versioned DLL function, borrowed input for one
    // synchronous call. The module must not retain these pointers.
    let result = unsafe { callback(&input) };
    let (keys, pointer, cursor) = policy(result);
    CURSOR.store(cursor, Ordering::Release);
    KEYS.store(keys, Ordering::Release);
    POINTER.store(pointer, Ordering::Release);
    keys
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_framework_holds_what_it_says_and_no_more() {
        assert_eq!(policy(0), (false, false, 0));
        assert_eq!(policy(1), (true, false, 0));
        assert_eq!(policy(2), (false, true, 0));
        assert_eq!(policy(3), (true, true, 0));
        // Unknown bits are not taken as either.
        let (keys, pointer, _) = policy(!3);
        assert!(!keys && !pointer);
    }
    #[test]
    fn the_cursor_is_the_one_asked_for_or_the_arrow() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{IDC_ARROW, IDC_HAND, IDC_NO};
        assert_eq!(policy(3 | 1 << 8), (true, true, 1));
        assert_eq!(
            policy(3 | 0xffff_0000),
            (true, true, 0),
            "only its own bits"
        );
        assert_eq!(
            (shape(0), shape(1), shape(6)),
            (IDC_ARROW, IDC_HAND, IDC_NO)
        );
        assert_eq!((shape(7), shape(255)), (IDC_ARROW, IDC_ARROW));
    }
}
