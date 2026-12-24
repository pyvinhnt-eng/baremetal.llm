//! Off-screen drawing, so that the panel only ever shows finished pixels.
//!
//! The app fills a dirty rectangle with the background before it draws the
//! text. Drawn straight into the scanout buffer that is visible as a flash.
//! [`ShadowFramebuffer`] gives the app a buffer in ordinary RAM and copies a
//! rectangle to the panel, row by row, when it is presented. Rows that came
//! out the same as last time are not copied: a hash of each shown row is kept,
//! because reading the uncached panel back would cost more than writing it.

use alloc::vec::Vec;

use platform_api::{Framebuffer, FramebufferInfo, Rect};

/// Draws in RAM and copies finished rectangles to `inner`. Without memory for
/// the buffer it passes everything straight through.
#[allow(missing_debug_implementations)]
pub struct ShadowFramebuffer<F: Framebuffer> {
    inner: F,
    pixels: Vec<u8>,
    /// Hash of each row as last copied; 0 before the first copy.
    shown: Vec<u64>,
}

/// Four independent lanes, so the multiplies of a row overlap.
fn row_hash(row: &[u8]) -> u64 {
    const PRIME: u64 = 0x100_0000_01b3;
    let mix = |hash: u64, word: u64| (hash.rotate_left(29) ^ word).wrapping_mul(PRIME);
    let mut lanes = [0xcbf2_9ce4_8422_2325u64, 1, 2, 3];
    let mut blocks = row.chunks_exact(32);
    for block in &mut blocks {
        for (lane, word) in lanes.iter_mut().zip(block.chunks_exact(8)) {
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(word);
            *lane = mix(*lane, u64::from_le_bytes(bytes));
        }
    }
    let mut hash = lanes.into_iter().fold(0, mix);
    for &byte in blocks.remainder() {
        hash = mix(hash, u64::from(byte));
    }
    hash | 1
}

/// The memory of a [`ShadowFramebuffer`]. It can be taken at start, before a
/// model is loaded, so that the model's memory estimate already sees it gone.
#[derive(Debug, Default)]
pub struct ShadowBuffers {
    pixels: Vec<u8>,
    shown: Vec<u64>,
}

impl ShadowBuffers {
    /// Room for `rows` rows of `stride` bytes; `None` without the memory.
    pub fn try_new(stride: usize, rows: usize) -> Option<Self> {
        let len = stride.checked_mul(rows)?;
        let mut buffers = Self::default();
        buffers.pixels.try_reserve_exact(len).ok()?;
        buffers.shown.try_reserve_exact(rows).ok()?;
        buffers.pixels.resize(len, 0);
        buffers.shown.resize(rows, 0);
        Some(buffers)
    }
}

impl<F: Framebuffer> ShadowFramebuffer<F> {
    /// Takes buffers allocated earlier; without them, or if they are too small
    /// for `inner`, drawing goes straight through. The panel must be all zero
    /// where the app has not drawn yet (as
    /// [`crate::inset::InsetFramebuffer`] leaves it).
    pub fn new(mut inner: F, buffers: Option<ShadowBuffers>) -> Self {
        let info = inner.info();
        let rows = info.height as usize;
        let len = (info.stride_bytes as usize * rows).min(inner.pixels_mut().len());
        let ShadowBuffers {
            mut pixels,
            mut shown,
        } = buffers.unwrap_or_default();
        if pixels.len() >= len && shown.len() >= rows {
            pixels.truncate(len);
            shown.truncate(rows);
        } else {
            pixels = Vec::new();
        }
        Self {
            inner,
            pixels,
            shown,
        }
    }

    /// Size of the off-screen buffer; 0 when drawing goes straight through.
    pub fn buffer_bytes(&self) -> usize {
        self.pixels.len()
    }

    pub fn inner(&self) -> &F {
        &self.inner
    }
}

impl<F: Framebuffer> Framebuffer for ShadowFramebuffer<F> {
    fn info(&self) -> FramebufferInfo {
        self.inner.info()
    }

    fn pixels_mut(&mut self) -> &mut [u8] {
        if self.pixels.is_empty() {
            self.inner.pixels_mut()
        } else {
            &mut self.pixels
        }
    }

    fn present(&mut self, dirty: Rect) {
        if self.pixels.is_empty() {
            self.inner.present(dirty);
            return;
        }
        let info = self.inner.info();
        let bpp = info.format.bytes_per_pixel();
        let stride = info.stride_bytes as usize;
        let left = dirty.x.min(info.width) as usize * bpp;
        let right = dirty.x.saturating_add(dirty.w).min(info.width) as usize * bpp;
        let bottom = dirty.y.saturating_add(dirty.h).min(info.height);
        if left >= right {
            return;
        }
        let width = info.width as usize * bpp;
        let front = self.inner.pixels_mut();
        let mut changed: Option<(u32, u32)> = None;
        for y in dirty.y..bottom {
            let start = y as usize * stride;
            let Some(row) = self.pixels.get(start..start + width) else {
                break;
            };
            let hash = row_hash(row);
            if self.shown[y as usize] == hash {
                continue;
            }
            let Some(target) = front.get_mut(start + left..start + right) else {
                break;
            };
            target.copy_from_slice(&row[left..right]);
            self.shown[y as usize] = hash;
            changed = Some((changed.map_or(y, |c| c.0), y));
        }
        if let Some((first, last)) = changed {
            self.inner.present(Rect {
                x: dirty.x,
                y: first,
                w: dirty.w,
                h: last - first + 1,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use platform_api::PixelFormat;

    /// A panel that keeps what was visible at each present.
    struct Panel {
        front: Vec<u8>,
        presents: Vec<Rect>,
    }

    impl Framebuffer for Panel {
        fn info(&self) -> FramebufferInfo {
            FramebufferInfo {
                width: 8,
                height: 4,
                stride_bytes: 32,
                format: PixelFormat::Xrgb8888,
            }
        }
        fn pixels_mut(&mut self) -> &mut [u8] {
            &mut self.front
        }
        fn present(&mut self, dirty: Rect) {
            self.presents.push(dirty);
        }
    }

    const ALL: Rect = Rect {
        x: 0,
        y: 0,
        w: 8,
        h: 4,
    };

    fn shadow() -> ShadowFramebuffer<Panel> {
        ShadowFramebuffer::new(
            Panel {
                front: vec![0; 128],
                presents: Vec::new(),
            },
            ShadowBuffers::try_new(32, 4),
        )
    }

    #[test]
    fn without_buffers_it_draws_straight_to_the_panel() {
        let panel = Panel {
            front: vec![0; 128],
            presents: Vec::new(),
        };
        let mut fb = ShadowFramebuffer::new(panel, None);
        assert_eq!(fb.buffer_bytes(), 0);
        fb.pixels_mut()[0] = 3;
        assert_eq!(fb.inner.front[0], 3);
        fb.present(ALL);
        assert_eq!(fb.inner.presents, [ALL]);
    }

    #[test]
    fn the_cleared_state_never_reaches_the_panel_and_equal_rows_are_not_copied() {
        let mut fb = shadow();
        assert_eq!(fb.buffer_bytes(), 128);
        fb.pixels_mut()[32..96].fill(7);
        fb.present(ALL);
        let first = fb.inner.front.clone();

        // A redraw: clear, then the same content again.
        fb.pixels_mut().fill(0);
        assert_eq!(fb.inner.front, first);
        fb.pixels_mut()[32..96].fill(7);
        fb.present(ALL);
        assert_eq!(fb.inner.front, first);
        assert_eq!(fb.inner.presents.len(), 1);

        // Only the changed row is copied and presented.
        fb.pixels_mut()[64..96].fill(9);
        fb.present(ALL);
        assert_eq!(fb.inner.front[64..96], [9; 32]);
        assert_eq!(fb.inner.front[32..64], first[32..64]);
        assert_eq!(fb.inner.presents[1], Rect { y: 2, h: 1, ..ALL });
    }

    #[test]
    fn a_partial_rectangle_copies_only_its_columns() {
        let mut fb = shadow();
        fb.pixels_mut()[0..32].fill(5);
        fb.present(Rect {
            x: 2,
            y: 0,
            w: 3,
            h: 1,
        });
        assert_eq!(fb.inner.front[8..20], [5; 12]);
        assert_eq!(fb.inner.front[0..8], [0; 8]);
        assert_eq!(fb.inner.front[20..32], [0; 12]);
    }
}
