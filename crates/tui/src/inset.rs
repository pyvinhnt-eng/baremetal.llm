//! Safe-area insets: keep the TUI clear of rounded corners, curved edges and
//! camera cut-outs.
//!
//! [`InsetFramebuffer`] presents a smaller framebuffer to the app (zero-copy:
//! a sub-slice of the real pixels with the real stride), and [`InsetBackend`]
//! shifts touch coordinates from panel space into that inset space.

use alloc::boxed::Box;

use platform_api::{Framebuffer, FramebufferInfo, InputEvent, Rect};

use crate::input::{InputBackend, InputItem, InputOrigin};

/// Pixels to keep clear on each side of the panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Insets {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl Insets {
    pub const NONE: Self = Self {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };

    /// Inner size for a `width x height` panel, or `None` if nothing is left.
    pub fn inner_size(&self, width: u32, height: u32) -> Option<(u32, u32)> {
        let w = width.checked_sub(self.left.checked_add(self.right)?)?;
        let h = height.checked_sub(self.top.checked_add(self.bottom)?)?;
        (w > 0 && h > 0).then_some((w, h))
    }
}

/// A framebuffer that exposes only the inset (safe) area of `inner`.
#[allow(missing_debug_implementations)]
pub struct InsetFramebuffer<F: Framebuffer> {
    inner: F,
    insets: Insets,
    info: FramebufferInfo,
    offset: usize,
    len: usize,
}

impl<F: Framebuffer> InsetFramebuffer<F> {
    /// Wraps `inner`, clearing the whole panel (margins included) to black
    /// once. Returns `inner` back if the insets leave no usable area.
    pub fn new(mut inner: F, insets: Insets) -> Result<Self, F> {
        let outer = inner.info();
        let bpp = outer.format.bytes_per_pixel();
        let stride = outer.stride_bytes as usize;
        let Some((w, h)) = insets.inner_size(outer.width, outer.height) else {
            return Err(inner);
        };
        let offset = insets.top as usize * stride + insets.left as usize * bpp;
        let len = stride * h as usize;
        // The sub-slice keeps the real stride, so its last row may run past
        // the panel's last byte only when `bottom == 0` and `left > 0`.
        if offset + len > inner.pixels_mut().len() {
            return Err(inner);
        }
        inner.pixels_mut().fill(0);
        inner.present(Rect {
            x: 0,
            y: 0,
            w: outer.width,
            h: outer.height,
        });
        Ok(Self {
            inner,
            insets,
            info: FramebufferInfo {
                width: w,
                height: h,
                stride_bytes: outer.stride_bytes,
                format: outer.format,
            },
            offset,
            len,
        })
    }

    pub fn insets(&self) -> Insets {
        self.insets
    }
}

impl<F: Framebuffer> Framebuffer for InsetFramebuffer<F> {
    fn info(&self) -> FramebufferInfo {
        self.info
    }

    fn pixels_mut(&mut self) -> &mut [u8] {
        let (offset, len) = (self.offset, self.len);
        &mut self.inner.pixels_mut()[offset..offset + len]
    }

    fn present(&mut self, dirty: Rect) {
        self.inner.present(Rect {
            x: dirty.x + self.insets.left,
            y: dirty.y + self.insets.top,
            w: dirty.w,
            h: dirty.h,
        });
    }
}

/// Shifts touch events from panel coordinates into inset coordinates.
/// Touches in the margins clamp to the nearest inset edge, so a drag that
/// slides into a margin still ends with its `Up`.
#[allow(missing_debug_implementations)]
pub struct InsetBackend {
    inner: Box<dyn InputBackend>,
    insets: Insets,
    width: u32,
    height: u32,
}

impl InsetBackend {
    /// `width`/`height` are the inset (app) size.
    pub fn new(inner: Box<dyn InputBackend>, insets: Insets, width: u32, height: u32) -> Self {
        Self {
            inner,
            insets,
            width,
            height,
        }
    }
}

/// Maps a panel-coordinate touch event into the inset application area.
pub fn inset_event(event: InputEvent, insets: Insets, width: u32, height: u32) -> InputEvent {
    match event {
        InputEvent::Touch {
            slot,
            phase,
            x,
            y,
            t_ns,
        } => InputEvent::Touch {
            slot,
            phase,
            x: x.saturating_sub(insets.left).min(width.saturating_sub(1)),
            y: y.saturating_sub(insets.top).min(height.saturating_sub(1)),
            t_ns,
        },
        other => other,
    }
}

impl InputBackend for InsetBackend {
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    fn origin(&self) -> InputOrigin {
        self.inner.origin()
    }

    fn poll(&mut self, now_ns: u64, sink: &mut dyn FnMut(InputItem)) {
        let (insets, w, h) = (self.insets, self.width, self.height);
        self.inner.poll(now_ns, &mut |item| {
            let item = match item {
                InputItem::Event(event) => InputItem::Event(inset_event(event, insets, w, h)),
                other => other,
            };
            sink(item);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;
    use platform_api::{PixelFormat, TouchPhase};

    struct MemFb {
        info: FramebufferInfo,
        px: Vec<u8>,
        presented: Vec<Rect>,
    }

    impl MemFb {
        fn new(w: u32, h: u32) -> Self {
            Self {
                info: FramebufferInfo {
                    width: w,
                    height: h,
                    stride_bytes: w * 4,
                    format: PixelFormat::Xrgb8888,
                },
                px: vec![0xAA; (w * h * 4) as usize],
                presented: Vec::new(),
            }
        }
    }

    impl Framebuffer for MemFb {
        fn info(&self) -> FramebufferInfo {
            self.info
        }
        fn pixels_mut(&mut self) -> &mut [u8] {
            &mut self.px
        }
        fn present(&mut self, dirty: Rect) {
            self.presented.push(dirty);
        }
    }

    const PHONE: Insets = Insets {
        left: 48,
        top: 110,
        right: 48,
        bottom: 90,
    };

    #[test]
    fn inner_size_and_degenerate_insets() {
        assert_eq!(PHONE.inner_size(1080, 2400), Some((984, 2200)));
        assert_eq!(Insets::NONE.inner_size(10, 10), Some((10, 10)));
        assert_eq!(PHONE.inner_size(96, 2400), None);
        assert_eq!(PHONE.inner_size(1080, 200), None);
    }

    #[test]
    fn draws_land_inside_margins_and_present_is_shifted() {
        let mut fb = InsetFramebuffer::new(MemFb::new(200, 300), PHONE)
            .ok()
            .unwrap();
        // Construction clears the whole panel once.
        assert!(fb.inner.px.iter().all(|&b| b == 0));
        let info = fb.info();
        assert_eq!((info.width, info.height), (104, 100));
        // Fill every inset pixel the way a renderer would.
        let stride = info.stride_bytes as usize;
        let px = fb.pixels_mut();
        for y in 0..info.height as usize {
            px[y * stride..y * stride + info.width as usize * 4].fill(0xFF);
        }
        fb.present(Rect {
            x: 1,
            y: 2,
            w: 3,
            h: 4,
        });
        assert_eq!(
            fb.inner.presented.last(),
            Some(&Rect {
                x: 49,
                y: 112,
                w: 3,
                h: 4
            })
        );
        for y in 0..300usize {
            for x in 0..200usize {
                let inside = (48..152).contains(&x) && (110..210).contains(&y);
                let b = fb.inner.px[(y * 200 + x) * 4];
                assert_eq!(b == 0xFF, inside, "pixel ({x},{y})");
            }
        }
    }

    #[test]
    fn rejects_insets_that_leave_nothing_or_overrun() {
        assert!(InsetFramebuffer::new(MemFb::new(90, 300), PHONE).is_err());
        let no_bottom = Insets {
            left: 4,
            top: 0,
            right: 0,
            bottom: 0,
        };
        assert!(InsetFramebuffer::new(MemFb::new(10, 10), no_bottom).is_err());
    }

    struct Scripted(Vec<InputItem>);
    impl InputBackend for Scripted {
        fn name(&self) -> &'static str {
            "scripted"
        }
        fn origin(&self) -> InputOrigin {
            InputOrigin::Touchscreen
        }
        fn poll(&mut self, _now: u64, sink: &mut dyn FnMut(InputItem)) {
            for item in self.0.drain(..) {
                sink(item);
            }
        }
    }

    fn touch(x: u32, y: u32) -> InputItem {
        InputItem::Event(InputEvent::Touch {
            slot: 0,
            phase: TouchPhase::Down,
            x,
            y,
            t_ns: 0,
        })
    }

    #[test]
    fn touches_shift_into_inset_space_and_clamp() {
        let items = vec![
            touch(48, 110),
            touch(500, 1000),
            touch(0, 0),
            touch(1079, 2399),
        ];
        let mut b = InsetBackend::new(Box::new(Scripted(items)), PHONE, 984, 2200);
        let mut out = Vec::new();
        b.poll(0, &mut |i| out.push(i));
        let xy: Vec<(u32, u32)> = out
            .iter()
            .map(|i| match i {
                InputItem::Event(InputEvent::Touch { x, y, .. }) => (*x, *y),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(xy, vec![(0, 0), (452, 890), (0, 0), (983, 2199)]);
    }
}
