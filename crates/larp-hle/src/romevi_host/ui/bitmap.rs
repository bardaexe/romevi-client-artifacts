// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional versioned bitmap callback. All layout and actions remain external.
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
    pub pads: u32,
    pub flags: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub wheel: i32,
}
#[repr(C)]
#[derive(Default)]
pub(crate) struct Frame {
    pub width: u32,
    pub height: u32,
    pub kind: u32,
    pub reserved: u32,
}
pub(crate) type Callback = unsafe extern "C" fn(*const Input, *mut Frame, *mut u8, usize) -> isize;
static CALLBACK: OnceLock<Callback> = OnceLock::new();
static BUFFER: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static WHEEL: AtomicI32 = AtomicI32::new(0);
static VISIBLE: AtomicBool = AtomicBool::new(false);
static STATUS_VISIBLE: AtomicBool = AtomicBool::new(false);
fn diagnostics() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("ROMEVI_UI_DIAGNOSTICS").as_deref() == Ok("1"))
}
fn trace(input: &Input, result: isize, frame: &Frame) {
    if !diagnostics() {
        return;
    }
    static LAST: Mutex<Option<(isize, u32, u32, u32, u32, u32, u32)>> = Mutex::new(None);
    let value = (
        result,
        input.flags,
        input.width,
        input.height,
        frame.width,
        frame.height,
        frame.kind,
    );
    if let Ok(mut last) = LAST.try_lock() {
        if *last != Some(value) {
            *last = Some(value);
            tracing::info!(
                result,
                flags = input.flags,
                client_width = input.width,
                client_height = input.height,
                width = frame.width,
                height = frame.height,
                kind = frame.kind,
                main_visible = VISIBLE.load(Ordering::Acquire),
                capture = super::capturing(),
                "private framework bitmap handoff"
            );
        }
    }
}
fn hide_status() {
    if STATUS_VISIBLE.swap(false, Ordering::AcqRel) {
        larp_gpu::overlay::external::hide_status();
    }
}
fn hide_main() {
    if VISIBLE.swap(false, Ordering::AcqRel) {
        larp_gpu::overlay::external::hide_middle();
        if let Ok(mut previous) = super::PREVIOUS.try_lock() {
            *previous = None;
        }
    }
}
// Loading retains mouse controls while allowing the title's startup input.
fn input_policy(kind: u32, published: bool) -> (bool, bool) {
    match (kind, published) {
        (1 | 2 | 4, true) => (true, true),
        (5, true) => (true, false),
        _ => (false, false),
    }
}
fn reject_frame() {
    hide_main();
    hide_status();
    super::capture(false, false);
}
pub(crate) fn install(callback: Callback) -> Result<(), String> {
    CALLBACK
        .set(callback)
        .map_err(|_| "Framework bitmap UI already registered".into())
}
pub(super) fn active() -> bool {
    CALLBACK.get().is_some()
}
pub(super) fn wheel(delta: i16) {
    let _ = WHEEL.fetch_update(Ordering::AcqRel, Ordering::Acquire, |value| {
        Some(value.saturating_add(i32::from(delta)).clamp(-2400, 2400))
    });
}
pub(super) fn call(mut input: Input) -> Option<bool> {
    let callback = CALLBACK.get()?;
    let Ok(mut buffer) = BUFFER.try_lock() else {
        return Some(super::capturing());
    };
    if buffer.is_empty() {
        buffer.resize(16 * 1024 * 1024, 0);
    }
    input.wheel = WHEEL.swap(0, Ordering::AcqRel);
    let mut frame = Frame::default();
    // SAFETY: retained versioned DLL function, disjoint owned input/output for
    // one synchronous call. The module must not retain these borrowed pointers.
    let result = unsafe { callback(&input, &mut frame, buffer.as_mut_ptr(), buffer.len()) };
    trace(&input, result, &frame);
    if input.flags != 0 {
        hide_status();
    }
    if result == -2 {
        return Some(super::capturing());
    }
    if result == -4 {
        hide_main();
        super::capture(false, false);
        return Some(false);
    }
    if matches!(result, -5 | -3) {
        let kind = if result == -5 { 5 } else { 4 };
        let (pointer, capture) = input_policy(kind, VISIBLE.load(Ordering::Acquire));
        super::capture(pointer, capture);
        return Some(capture);
    }
    if frame.kind != 3 {
        hide_status();
    }
    if result <= 0 {
        let capture = result == 0;
        super::capture(capture, capture);
        hide_main();
        if let Ok(mut previous) = super::PREVIOUS.try_lock() {
            *previous = None;
        }
        return Some(capture);
    }
    let Some(bytes) = usize::try_from(result)
        .ok()
        .and_then(|length| buffer.get(..length))
    else {
        tracing::warn!(
            result,
            "framework frame exceeds caller-owned buffer; gameplay input released"
        );
        reject_frame();
        return Some(false);
    };
    let accepted = match frame.kind {
        1 | 4 | 5 => {
            let viewport = if matches!(frame.kind, 4 | 5) {
                (frame.width, frame.height)
            } else {
                (input.width, input.height)
            };
            let accepted = larp_gpu::overlay::external::show_bitmap(
                frame.width,
                frame.height,
                viewport,
                bytes,
            );
            if diagnostics() {
                tracing::info!(
                    accepted,
                    bytes = bytes.len(),
                    width = frame.width,
                    height = frame.height,
                    ?viewport,
                    "private framework bitmap publication"
                );
            }
            if accepted {
                if let Ok(mut previous) = super::PREVIOUS.try_lock() {
                    *previous = None;
                }
            }
            accepted
        }
        2 => super::text(bytes),
        3 => {
            hide_main();
            let accepted = larp_gpu::overlay::external::show_status_bitmap(
                frame.width,
                frame.height,
                (input.width, input.height),
                bytes,
            );
            if accepted {
                STATUS_VISIBLE.store(true, Ordering::Release);
            } else {
                hide_status();
            }
            accepted
        }
        _ => false,
    };
    if !accepted {
        tracing::warn!(
            kind = frame.kind,
            width = frame.width,
            height = frame.height,
            bytes = bytes.len(),
            "framework frame publication rejected; gameplay input released"
        );
        reject_frame();
        return Some(false);
    }
    if frame.kind != 3 {
        VISIBLE.store(true, Ordering::Release);
    }
    let (pointer, capture) = input_policy(frame.kind, accepted);
    super::capture(pointer, capture);
    Some(capture)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loading_controls_do_not_withhold_title_startup_input() {
        assert_eq!(input_policy(5, true), (true, false));
        assert_eq!(input_policy(4, true), (true, true));
        assert_eq!(input_policy(1, true), (true, true));
        assert_eq!(input_policy(3, true), (false, false));
        // The global gameplay gate must agree with the loading return value;
        // mouse control alone cannot make GameInput treat loading as a menu.
        let (pointer, keys) = input_policy(5, true);
        super::super::capture(pointer, keys);
        assert!(super::super::pointer_capturing());
        assert!(!super::super::capturing());
        super::super::capture(false, false);
    }
    #[test]
    fn rejected_or_never_published_frames_do_not_capture_gameplay() {
        // Given a modal/menu image rejected by the host, or an unchanged
        // response whose initial image was never accepted.
        let unpublished = [1, 2, 4, 5];
        // When the channel decides who owns pointer and gameplay input.
        let policies = unpublished.map(|kind| input_policy(kind, false));
        // Then no invisible image owns either input channel.
        assert_eq!(policies, [(false, false); 4]);
        assert_eq!(input_policy(99, true), (false, false));
    }
}
