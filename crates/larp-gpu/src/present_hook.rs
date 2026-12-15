// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A frame is about to be presented: an optional hook for an external
//! framework (ROME VI host ABI, `romevi_present_v1`).
//!
//! The layer knows nothing of what the framework draws. Once a frame, after
//! the title's picture and planes are in the back buffer and before the
//! layer's own panel and the present, it calls the hook with the device, its
//! open command list and the back buffer, on both present paths (the plain
//! one and frame generation's).
//!
//! ```c
//! typedef struct {
//!     uint32_t size, version;       // sizeof(Present), 1
//!     ID3D12Device* device;
//!     ID3D12GraphicsCommandList* list; // open; runs before the present
//!     ID3D12Resource* target;       // the back buffer, in RENDER_TARGET: leave it so
//!     uint32_t format;              // its DXGI_FORMAT
//!     uint32_t width, height;
//!     uint32_t color;               // 0 SDR, 1 HDR10 (PQ, BT.2020)
//!     float paper_white;            // SDR white on HDR10, in nits
//!     void (*keep)(void* context, IUnknown* object);
//!     void* keep_context;
//! } Present;
//! void romevi_present_v1(const Present* present);
//! ```
//!
//! `keep` takes a reference to a D3D12 object the list uses (an upload
//! buffer, a texture about to be dropped) and lets it go, on whatever thread,
//! once the list has run. The hook must not keep the borrowed pointers past
//! the call or submit work of its own on the layer's queue. It may set the
//! list's pipeline, root signature, descriptor heaps, viewport and targets:
//! the layer sets everything it records after it. Without a hook nothing
//! changes, and a framework without one draws nothing over the game.
use std::ffi::c_void;
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::core::{IUnknown, Interface};

#[repr(C)]
pub struct Present {
    pub size: u32,
    pub version: u32,
    pub device: *mut c_void,
    pub list: *mut c_void,
    pub target: *mut c_void,
    pub format: u32,
    pub width: u32,
    pub height: u32,
    pub color: u32,
    pub paper_white: f32,
    pub keep: unsafe extern "C" fn(*mut c_void, *mut c_void),
    pub keep_context: *mut c_void,
}

// The ABI: 72 bytes, whatever changes around it.
const _: () = assert!(std::mem::size_of::<Present>() == 72);

pub type Callback = unsafe extern "C" fn(*const Present);

/// What a hook kept alive for a list: D3D12 objects, free-threaded.
pub(crate) struct Kept(#[allow(dead_code)] Vec<IUnknown>);

// SAFETY: only D3D12 objects are kept (the ABI says so), which are
// free-threaded; the only thing done with them elsewhere is their release.
unsafe impl Send for Kept {}

static CALLBACK: OnceLock<Callback> = OnceLock::new();

pub fn install(callback: Callback) -> Result<(), String> {
    CALLBACK
        .set(callback)
        .map_err(|_| "a present hook is already registered".into())
}

/// Whether a framework draws into the frames: the back buffer is made a
/// render target for it.
pub(crate) fn active() -> bool {
    CALLBACK.get().is_some()
}

unsafe extern "C" fn keep(context: *mut c_void, object: *mut c_void) {
    if context.is_null() {
        return;
    }
    // SAFETY: `context` is the list `record` passed for this call only;
    // `object` is a live COM object the hook lends, of which we take our
    // own reference.
    let (kept, object) = unsafe {
        (
            &mut *context.cast::<Vec<IUnknown>>(),
            IUnknown::from_raw_borrowed(&object),
        )
    };
    if let Some(object) = object {
        kept.push(object.clone());
    }
}

/// Call the hook for a frame whose back buffer `back` is a render target in
/// `list`. What it hands to `keep` comes back, for the caller to retire once
/// the list has run.
pub(crate) fn record(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    size: [u32; 2],
    format: DXGI_FORMAT,
) -> Option<Kept> {
    let callback = CALLBACK.get()?;
    let mut kept: Vec<IUnknown> = Vec::new();
    let hdr = crate::hdr::hdr_active();
    let present = Present {
        size: std::mem::size_of::<Present>() as u32,
        version: 1,
        device: host.device.as_raw(),
        list: list.as_raw(),
        target: back.as_raw(),
        format: format.0 as u32,
        width: size[0],
        height: size[1],
        color: u32::from(hdr),
        paper_white: crate::hdr::paper_white(),
        keep,
        keep_context: (&mut kept as *mut Vec<IUnknown>).cast(),
    };
    // SAFETY: the registered versioned export, called synchronously with
    // objects that live through the call; it must not retain them.
    unsafe { callback(&present) };
    (!kept.is_empty()).then_some(Kept(kept))
}
