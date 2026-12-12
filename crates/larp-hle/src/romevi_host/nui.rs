//! Optional versioned bridge for a framework's web pages (NUI). The pages,
//! their browser and what they mean stay in the external DLL: the layer
//! gives it the mouse and keyboard and shows the picture it hands back
//! over the game (`larp_gpu::nui`).
//!
//! Export `romevi_nui_v1`, called on each input poll:
//!
//! ```c
//! intptr_t romevi_nui_v1(const Input* input, Frame* frame, uint8_t* buffer, size_t capacity);
//! ```
//!
//! It returns the bytes of a new picture written to `buffer` (BGRA, 8 bits
//! each, colour premultiplied by alpha, `frame.width * frame.height * 4`),
//! `0` to keep what is shown, or `-1` to show nothing. `frame.flags` says
//! who has the input: bit 0 the pages have the keyboard (the title gets no
//! keys or pad), bit 1 they have the mouse (the title's camera rests and
//! the cursor shows).
use std::sync::{
    Mutex, OnceLock,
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
#[repr(C)]
#[derive(Default)]
pub(crate) struct Frame {
    pub width: u32,
    pub height: u32,
    pub flags: u32,
    pub reserved: u32,
}
pub(crate) type Callback = unsafe extern "C" fn(*const Input, *mut Frame, *mut u8, usize) -> isize;
const KEEP: isize = 0;
static CALLBACK: OnceLock<Callback> = OnceLock::new();
static BUFFER: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static WHEEL: AtomicI32 = AtomicI32::new(0);
static KEYS: AtomicBool = AtomicBool::new(false);
static POINTER: AtomicBool = AtomicBool::new(false);
pub(crate) fn install(callback: Callback) -> Result<(), String> {
    CALLBACK
        .set(callback)
        .map_err(|_| "Framework pages already registered".into())
}
pub fn active() -> bool {
    CALLBACK.get().is_some()
}
/// The pages have the keyboard: the title gets no keys.
pub fn capturing() -> bool {
    KEYS.load(Ordering::Acquire)
}
/// The pages have the mouse.
pub fn pointer_capturing() -> bool {
    POINTER.load(Ordering::Acquire)
}
pub(super) fn wheel(delta: i16) {
    let _ = WHEEL.fetch_update(Ordering::AcqRel, Ordering::Acquire, |value| {
        Some(value.saturating_add(i32::from(delta)).clamp(-2400, 2400))
    });
}
/// Who has the input after a call that returned `result` with `flags`: a
/// picture that was refused or is hidden has neither.
fn policy(result: isize, accepted: bool, flags: u32) -> (bool, bool) {
    if result < KEEP || !accepted {
        return (false, false);
    }
    (flags & 1 != 0, flags & 2 != 0)
}
/// One poll: the keys held (virtual key, with the character above bit 8)
/// and whether the layer's own menu is open. True while the pages have
/// the keyboard.
pub fn input(keys: &[u32], blocked: bool) -> bool {
    let Some(callback) = CALLBACK.get() else {
        return false;
    };
    let Ok(mut buffer) = BUFFER.try_lock() else {
        return capturing();
    };
    if buffer.is_empty() {
        buffer.resize(
            larp_gpu::nui::MAX_WIDTH as usize * larp_gpu::nui::MAX_HEIGHT as usize * 4,
            0,
        );
    }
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
    // window belonging to this process may provide the pages' mouse.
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
    let mut frame = Frame::default();
    // SAFETY: retained versioned DLL function, disjoint owned input/output for
    // one synchronous call. The module must not retain these borrowed pointers.
    let result = unsafe { callback(&input, &mut frame, buffer.as_mut_ptr(), buffer.len()) };
    let accepted = match result {
        KEEP => true,
        length if length > 0 => {
            let shown = usize::try_from(length)
                .ok()
                .and_then(|length| buffer.get(..length))
                .is_some_and(|bytes| larp_gpu::nui::show(frame.width, frame.height, bytes));
            if !shown {
                tracing::warn!(
                    result,
                    width = frame.width,
                    height = frame.height,
                    "framework pages: picture refused; gameplay input released"
                );
            }
            shown
        }
        _ => {
            larp_gpu::nui::hide();
            false
        }
    };
    let (keys, pointer) = policy(result, accepted, frame.flags);
    KEYS.store(keys, Ordering::Release);
    POINTER.store(pointer, Ordering::Release);
    keys
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hidden_or_refused_pages_never_hold_the_input() {
        // Given pages that ask for the keyboard and the mouse.
        let flags = 3;
        // When their picture is hidden, or was refused by the layer.
        // Then the title keeps both.
        assert_eq!(policy(-1, false, flags), (false, false));
        assert_eq!(policy(64, false, flags), (false, false));
        // A shown or unchanged picture has what it asks for, no more.
        assert_eq!(policy(64, true, flags), (true, true));
        assert_eq!(policy(KEEP, true, 1), (true, false));
        assert_eq!(policy(KEEP, true, 2), (false, true));
        assert_eq!(policy(KEEP, true, 0), (false, false));
    }
}
