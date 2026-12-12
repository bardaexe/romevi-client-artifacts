//! A framework's web pages (NUI) over the frame.
//!
//! The external framework hands the layer one picture of its pages as big
//! as the window or smaller: BGRA, 8 bits each, colour premultiplied by
//! alpha, transparent where the game shows through. The present draws it
//! over the whole back buffer after the title's own planes and under the
//! layer's panels, with the planes' blend (one, one minus source alpha;
//! `crate::planes`), so a picture smaller than the window is stretched.
//!
//! The picture is kept here until the framework gives another or hides
//! it; its texture is filled again only when the picture changed.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::host::transition;

/// The largest picture taken: 4K.
pub const MAX_WIDTH: u32 = 3840;
/// As [`MAX_WIDTH`].
pub const MAX_HEIGHT: u32 = 2160;

struct Picture {
    number: u64,
    width: u32,
    height: u32,
    bgra: Arc<Vec<u8>>,
}

/// The picture's texture, and the picture it holds.
struct Texture {
    resource: ID3D12Resource,
    width: u32,
    height: u32,
    number: u64,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Texture {}

static PICTURE: Mutex<Option<Picture>> = Mutex::new(None);
static TEXTURE: Mutex<Option<Texture>> = Mutex::new(None);
static SHOWN: AtomicBool = AtomicBool::new(false);
static NUMBER: AtomicU64 = AtomicU64::new(0);

/// Whether `bgra` is a whole picture of `width` by `height` the layer takes.
fn valid(width: u32, height: u32, bgra: &[u8]) -> bool {
    width != 0
        && height != 0
        && width <= MAX_WIDTH
        && height <= MAX_HEIGHT
        && bgra.len() == width as usize * height as usize * 4
}

/// Shows `bgra` (premultiplied, `width` by `height`) over the game from
/// the next present on. False, and nothing shown, if it is not a picture.
pub fn show(width: u32, height: u32, bgra: &[u8]) -> bool {
    if !valid(width, height, bgra) {
        hide();
        return false;
    }
    let picture = Picture {
        number: NUMBER.fetch_add(1, Ordering::Relaxed) + 1,
        width,
        height,
        bgra: Arc::new(bgra.to_vec()),
    };
    *PICTURE.lock().unwrap_or_else(|e| e.into_inner()) = Some(picture);
    SHOWN.store(true, Ordering::Release);
    true
}

/// Shows the pages no more.
pub fn hide() {
    if SHOWN.swap(false, Ordering::AcqRel) {
        *PICTURE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// Whether a present has a picture to draw.
pub(crate) fn shown() -> bool {
    SHOWN.load(Ordering::Acquire)
}

fn texture(host: &crate::host::Host, width: u32, height: u32) -> Option<ID3D12Resource> {
    let heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_DEFAULT,
        ..Default::default()
    };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(width),
        Height: height,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation of a texture.
    match unsafe {
        host.device.CreateCommittedResource(
            &heap,
            D3D12_HEAP_FLAG_NONE,
            &desc,
            D3D12_RESOURCE_STATE_COPY_DEST,
            None,
            &mut made,
        )
    } {
        Ok(()) => made,
        Err(e) => {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Ordering::Relaxed) {
                tracing::warn!(error = %e, width, height, "framework pages: no texture for their picture, they are not shown");
            }
            None
        }
    }
}

/// Records into `list` the draw of the pages' picture over all of `back`,
/// a render target of `size` and `format` (the state it is left in),
/// filling the picture's texture first if the picture changed. Returns
/// what the caller keeps until the list has run; `None` if nothing was
/// recorded. The draw leaves the list's state as [`crate::planes::record`]
/// does.
pub(crate) fn record(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    size: [u32; 2],
    format: DXGI_FORMAT,
) -> Option<Vec<ID3D12Resource>> {
    let (number, width, height, bgra) = {
        let picture = PICTURE.lock().unwrap_or_else(|e| e.into_inner());
        let picture = picture.as_ref()?;
        (
            picture.number,
            picture.width,
            picture.height,
            Arc::clone(&picture.bgra),
        )
    };
    let mut kept = Vec::new();
    let mut slot = TEXTURE.lock().unwrap_or_else(|e| e.into_inner());
    if slot
        .as_ref()
        .is_some_and(|t| (t.width, t.height) != (width, height))
    {
        // A list still running may read the old one.
        if let Some(old) = slot.take() {
            kept.push(old.resource);
        }
    }
    let fresh = slot.is_none();
    if fresh {
        *slot = Some(Texture {
            resource: texture(host, width, height)?,
            width,
            height,
            number: 0,
        });
    }
    let held = slot.as_mut()?;
    if held.number != number {
        let pitch =
            (u64::from(width) * 4).next_multiple_of(u64::from(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT));
        let (buffer, data) =
            host.upload_buffer(crate::hostmem::Pool::Upload, pitch * u64::from(height))?;
        let row = width as usize * 4;
        for (y, line) in bgra.chunks_exact(row).enumerate() {
            // SAFETY: the new mapped buffer holds pitch bytes for each of height rows.
            unsafe {
                std::ptr::copy_nonoverlapping(line.as_ptr(), data.add(y * pitch as usize), row)
            };
        }
        let from = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: a borrowed pointer the location never releases.
            pResource: unsafe { std::mem::transmute_copy(&buffer) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        Width: width,
                        Height: height,
                        Depth: 1,
                        RowPitch: pitch as u32,
                    },
                },
            },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as above.
            pResource: unsafe { std::mem::transmute_copy(&held.resource) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                SubresourceIndex: 0,
            },
        };
        // SAFETY: an open list; our texture rests readable by pixel shaders
        // (a new one is a copy destination) and holds the footprint; the
        // caller keeps the buffer until the list has run.
        unsafe {
            if !fresh {
                list.ResourceBarrier(&[transition(
                    &held.resource,
                    D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                )]);
            }
            list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
            list.ResourceBarrier(&[transition(
                &held.resource,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
            )]);
        }
        held.number = number;
        kept.push(buffer);
    }
    if !crate::planes::record(
        host,
        list,
        back,
        size,
        format,
        &held.resource,
        DXGI_FORMAT_B8G8R8A8_UNORM,
        true,
    ) {
        return (!kept.is_empty()).then_some(kept);
    }
    kept.push(held.resource.clone());
    Some(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_pictures_within_bounds_are_taken() {
        assert!(valid(2, 1, &[0; 8]));
        assert!(!valid(2, 1, &[0; 6]));
        assert!(!valid(0, 1, &[]));
        assert!(!valid(
            MAX_WIDTH + 1,
            1,
            &vec![0; (MAX_WIDTH as usize + 1) * 4]
        ));
    }

    #[test]
    fn a_refused_or_hidden_picture_is_not_shown() {
        assert!(show(1, 1, &[0, 0, 0, 255]));
        assert!(shown());
        assert!(!show(1, 1, &[0; 3]));
        assert!(!shown());
        assert!(show(1, 1, &[0; 4]));
        hide();
        assert!(!shown() && PICTURE.lock().unwrap().is_none());
    }
}
