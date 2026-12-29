// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Validated external UI pixels; no product state or rendering pipeline changes.
use larp_overlay::Picture;
#[derive(Clone)]
pub(super) struct Bitmap {
    width: u32,
    height: u32,
    viewport: (u32, u32),
    pixels: Vec<[u8; 3]>,
}
impl Bitmap {
    pub(super) fn new(width: u32, height: u32, viewport: (u32, u32), rgb: &[u8]) -> Option<Self> {
        if width == 0
            || height == 0
            || width > 4096
            || height > 4096
            || viewport.0 < width
            || viewport.1 < height
        {
            return None;
        }
        let length = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(3)?;
        if length != rgb.len() || length > 16 * 1024 * 1024 {
            return None;
        }
        Some(Self {
            width,
            height,
            viewport,
            pixels: rgb.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect(),
        })
    }
    pub(super) fn picture(&self, viewport: (u32, u32)) -> Option<Picture> {
        let width =
            (u64::from(self.width) * u64::from(viewport.0) / u64::from(self.viewport.0)) as u32;
        let height =
            (u64::from(self.height) * u64::from(viewport.1) / u64::from(self.viewport.1)) as u32;
        if width == 0
            || height == 0
            || width > 8192
            || height > 8192
            || u64::from(width) * u64::from(height) > 16 * 1024 * 1024
        {
            return None;
        }
        if (width, height) == (self.width, self.height) {
            return Some(opaque(width, height, self.pixels.clone()));
        }
        let mut pixels = Vec::with_capacity(width as usize * height as usize);
        for y in 0..height {
            for x in 0..width {
                let sx = ((x as f32 + 0.5) * self.width as f32 / width as f32 - 0.5)
                    .clamp(0.0, (self.width - 1) as f32);
                let sy = ((y as f32 + 0.5) * self.height as f32 / height as f32 - 0.5)
                    .clamp(0.0, (self.height - 1) as f32);
                let (x0, y0) = (sx as u32, sy as u32);
                let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
                let sample = |xx, yy| self.pixels[(yy * self.width + xx) as usize];
                let (a, b, c, d) = (
                    sample(x0, y0),
                    sample(x1, y0),
                    sample(x0, y1),
                    sample(x1, y1),
                );
                let (fx, fy) = (sx - x0 as f32, sy - y0 as f32);
                pixels.push(std::array::from_fn(|i| {
                    ((f32::from(a[i]) * (1.0 - fx) + f32::from(b[i]) * fx) * (1.0 - fy)
                        + (f32::from(c[i]) * (1.0 - fx) + f32::from(d[i]) * fx) * fy)
                        .round() as u8
                }));
            }
        }
        Some(opaque(width, height, pixels))
    }
}
/// A picture without transparency or rounded corners.
fn opaque(width: u32, height: u32, pixels: Vec<[u8; 3]>) -> Picture {
    let alpha = vec![u8::MAX; pixels.len()];
    Picture {
        width,
        height,
        pixels,
        alpha,
        corner: 0,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_dimensions_and_span() {
        assert!(Bitmap::new(0, 1, (1, 1), &[]).is_none());
        assert!(Bitmap::new(2, 1, (2, 1), &[0; 3]).is_none());
        assert!(Bitmap::new(2, 1, (1, 1), &[0; 6]).is_none());
    }
    #[test]
    fn maps_client_pixels_to_backbuffer() {
        let image = Bitmap::new(2, 1, (4, 2), &[255, 0, 0, 0, 0, 255]).unwrap();
        let picture = image.picture((8, 4)).unwrap();
        assert_eq!((picture.width, picture.height), (4, 2));
        assert_eq!(picture.pixels[0], [255, 0, 0]);
        assert_eq!(picture.pixels[3], [0, 0, 255]);
    }
}
