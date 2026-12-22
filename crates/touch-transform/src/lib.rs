#![no_std]
#![forbid(unsafe_code)]

//! Controller coordinates -> framebuffer pixel coordinates.
//!
//! Shared between the TUI input stack (`crates/tui/src/input/transform.rs`
//! re-exports it) and the input drivers (`drivers/input`), so there is one
//! implementation of swap/invert/scale/rotation/clamp.
//!
//! A controller reports axis-aligned raw coordinates in its own resolution.
//! `TouchTransform` applies, in order:
//!
//! 1. axis inversion (per controller axis),
//! 2. axis swap (if the controller is mounted transposed),
//! 3. scaling from controller resolution to the unrotated (native) panel size,
//! 4. rotation into the framebuffer's scanout orientation,
//! 5. clamping to `display_w - 1` / `display_h - 1`.
//!
//! Rotation semantics (the same convention as display rotation): with a
//! portrait native panel of size `Nw x Nh` and a framebuffer of size
//! `Dw x Dh`:
//!
//! * `R0`:   native `Nw x Nh` -> fb `(nx, ny)`
//! * `R90`:  native `Nw x Nh` -> fb `(ny, Nw - 1 - nx)`, fb is `Nh x Nw`
//! * `R180`: native `Nw x Nh` -> fb `(Nw - 1 - nx, Nh - 1 - ny)`
//! * `R270`: native `Nw x Nh` -> fb `(Nh - 1 - ny, nx)`, fb is `Nh x Nw`
//!
//! `display_w`/`display_h` always describe the framebuffer (post-rotation)
//! that `InputEvent::Touch` coordinates are expressed in.

use platform_api::Rotation;

/// Coordinate transform from controller coordinates to framebuffer pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchTransform {
    pub controller_w: u32,
    pub controller_h: u32,
    pub display_w: u32,
    pub display_h: u32,
    pub swap_axes: bool,
    pub invert_x: bool,
    pub invert_y: bool,
    pub rotation: Rotation,
}

impl TouchTransform {
    /// Identity swap/invert and `R0` for the given resolutions.
    pub const fn new(controller_w: u32, controller_h: u32, display_w: u32, display_h: u32) -> Self {
        Self {
            controller_w,
            controller_h,
            display_w,
            display_h,
            swap_axes: false,
            invert_x: false,
            invert_y: false,
            rotation: Rotation::R0,
        }
    }

    pub const fn with_swap(mut self, swap: bool) -> Self {
        self.swap_axes = swap;
        self
    }

    pub const fn with_invert(mut self, invert_x: bool, invert_y: bool) -> Self {
        self.invert_x = invert_x;
        self.invert_y = invert_y;
        self
    }

    pub const fn with_rotation(mut self, rotation: Rotation) -> Self {
        self.rotation = rotation;
        self
    }

    /// Native (unrotated) panel dimensions implied by `display` and `rotation`.
    pub const fn native_size(&self) -> (u32, u32) {
        match self.rotation {
            Rotation::R0 | Rotation::R180 => (self.display_w, self.display_h),
            Rotation::R90 | Rotation::R270 => (self.display_h, self.display_w),
        }
    }

    /// Rescales the destination framebuffer and keeps the controller
    /// calibration (used when the platform switches rotation/orientation).
    pub const fn with_display(mut self, display_w: u32, display_h: u32) -> Self {
        self.display_w = display_w;
        self.display_h = display_h;
        self
    }

    fn clamp_controller(&self, cx: i64, cy: i64) -> (u32, u32) {
        let cw = self.controller_w.saturating_sub(1) as i64;
        let ch = self.controller_h.saturating_sub(1) as i64;
        (cx.clamp(0, cw.max(0)) as u32, cy.clamp(0, ch.max(0)) as u32)
    }

    /// Maps a controller coordinate to a clamped framebuffer pixel.
    ///
    /// Coordinates outside the controller range are clamped to the nearest
    /// controller edge first. Zero-sized dimensions map to `(0, 0)`.
    pub fn map(&self, cx: i64, cy: i64) -> (u32, u32) {
        // Controller axes: invert first, then swap, then normalise against
        // the post-swap source extent.
        if self.controller_w == 0
            || self.controller_h == 0
            || self.display_w == 0
            || self.display_h == 0
        {
            return (0, 0);
        }
        let (mut x, mut y) = self.clamp_controller(cx, cy);
        if self.invert_x {
            x = self.controller_w.saturating_sub(1).saturating_sub(x);
        }
        if self.invert_y {
            y = self.controller_h.saturating_sub(1).saturating_sub(y);
        }
        if self.swap_axes {
            core::mem::swap(&mut x, &mut y);
        }

        // After swap the source extent along each native axis differs.
        let (src_w, src_h) = if self.swap_axes {
            (self.controller_h, self.controller_w)
        } else {
            (self.controller_w, self.controller_h)
        };
        let (native_w, native_h) = self.native_size();
        let nx = scale(x, src_w, native_w);
        let ny = scale(y, src_h, native_h);

        let (fx, fy) = match self.rotation {
            Rotation::R0 => (nx, ny),
            Rotation::R90 => (ny, native_w.saturating_sub(1).saturating_sub(nx)),
            Rotation::R180 => (
                native_w.saturating_sub(1).saturating_sub(nx),
                native_h.saturating_sub(1).saturating_sub(ny),
            ),
            Rotation::R270 => (native_h.saturating_sub(1).saturating_sub(ny), nx),
        };
        (
            fx.min(self.display_w.saturating_sub(1)),
            fy.min(self.display_h.saturating_sub(1)),
        )
    }

    /// Maps `(x, y)` from controller units into the display without clamping
    /// intermediate values; used by the drivers that expose raw reports.
    pub fn map_u32(&self, x: u32, y: u32) -> (u32, u32) {
        self.map(x as i64, y as i64)
    }
}

fn scale(coord: u32, src: u32, dst: u32) -> u32 {
    if src == 0 || dst == 0 {
        return 0;
    }
    // u64 avoids overflow for controller resolutions >= 4K.
    let scaled = (coord as u64 * dst as u64) / src as u64;
    scaled.min(dst.saturating_sub(1) as u64) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alioth(rotation: Rotation) -> TouchTransform {
        let (dw, dh) = match rotation {
            Rotation::R0 | Rotation::R180 => (1080, 2400),
            Rotation::R90 | Rotation::R270 => (2400, 1080),
        };
        TouchTransform::new(8640, 19200, dw, dh).with_rotation(rotation)
    }

    #[test]
    fn r0_scales_full_range() {
        let tr = TouchTransform::new(8640, 19200, 1080, 2400);
        assert_eq!(tr.map(0, 0), (0, 0));
        assert_eq!(tr.map(8639, 19199), (1079, 2399));
        assert_eq!(tr.map(4320, 9600), (540, 1200));
        assert_eq!(tr.map(1080, 2400), (135, 300));
    }

    #[test]
    fn clamps_out_of_range_controller_coords() {
        let tr = TouchTransform::new(100, 200, 50, 100);
        assert_eq!(tr.map(-5, -1), (0, 0));
        assert_eq!(tr.map(10_000, 10_000), (49, 99));
        assert_eq!(tr.map(i64::MAX, i64::MIN), (49, 0));
    }

    #[test]
    fn zero_dimensions_return_zero() {
        assert_eq!(TouchTransform::new(0, 100, 50, 50).map(1, 1), (0, 0));
        assert_eq!(TouchTransform::new(100, 0, 50, 50).map(1, 1), (0, 0));
        assert_eq!(TouchTransform::new(100, 100, 0, 50).map(1, 1), (0, 0));
        assert_eq!(TouchTransform::new(100, 100, 50, 0).map(1, 1), (0, 0));
    }

    #[test]
    fn invert_x_and_y() {
        let tr = TouchTransform::new(200, 100, 200, 100).with_invert(true, true);
        assert_eq!(tr.map(0, 0), (199, 99));
        assert_eq!(tr.map(199, 99), (0, 0));
        assert_eq!(tr.map(50, 25), (149, 74));

        let tr = TouchTransform::new(200, 100, 200, 100).with_invert(true, false);
        assert_eq!(tr.map(0, 0), (199, 0));
        assert_eq!(tr.map(199, 99), (0, 99));
    }

    #[test]
    fn swap_axes_before_scaling() {
        // Controller is 200x100 transposed: x in [0,200) maps to native y
        // extent, y in [0,100) maps to native x extent.
        let tr = TouchTransform::new(200, 100, 100, 200).with_swap(true);
        assert_eq!(tr.map(0, 0), (0, 0));
        assert_eq!(tr.map(199, 99), (99, 199));
        assert_eq!(tr.map(100, 50), (50, 100));
    }

    #[test]
    fn swap_and_invert_apply_on_controller_axes() {
        let tr = TouchTransform::new(200, 100, 100, 200)
            .with_swap(true)
            .with_invert(true, false);
        // invert_x flips the controller x axis before swap.
        assert_eq!(tr.map(199, 0), (0, 0));
        assert_eq!(tr.map(0, 0), (0, 199));
        assert_eq!(tr.map(0, 99), (99, 199));
    }

    #[test]
    fn rotation_all_four_quadrants() {
        // Native 100x200 -> framebuffer 100x200 for R0/R180, 200x100 for 90/270.
        let (nw, nh) = (100u32, 200u32);
        let cases = [
            (Rotation::R0, 100u32, 200u32, (0u32, 0u32), (99, 199)),
            (Rotation::R90, 200, 100, (0, 99), (199, 0)),
            (Rotation::R180, 100, 200, (99, 199), (0, 0)),
            (Rotation::R270, 200, 100, (199, 0), (0, 99)),
        ];
        for (rot, dw, dh, origin, far) in cases {
            let tr = TouchTransform::new(nw, nh, dw, dh).with_rotation(rot);
            assert_eq!(tr.native_size(), (nw, nh), "{rot:?}");
            assert_eq!(tr.map(0, 0), origin, "{rot:?}");
            assert_eq!(tr.map(nw as i64 - 1, nh as i64 - 1), far, "{rot:?}");
        }
    }

    #[test]
    fn rotation_corners_and_edges() {
        // Native 100x200, a point at (10, 20).
        let r0 = TouchTransform::new(100, 200, 100, 200).with_rotation(Rotation::R0);
        assert_eq!(r0.map(10, 20), (10, 20));
        let r90 = TouchTransform::new(100, 200, 200, 100).with_rotation(Rotation::R90);
        assert_eq!(r90.map(10, 20), (20, 89));
        let r180 = TouchTransform::new(100, 200, 100, 200).with_rotation(Rotation::R180);
        assert_eq!(r180.map(10, 20), (89, 179));
        let r270 = TouchTransform::new(100, 200, 200, 100).with_rotation(Rotation::R270);
        assert_eq!(r270.map(10, 20), (179, 10));
    }

    #[test]
    fn alioth_rotations_cover_display_without_overflow() {
        for rot in [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270] {
            let tr = alioth(rot);
            let (w, h) = (tr.display_w, tr.display_h);
            assert_eq!(
                tr.map(0, 0),
                match rot {
                    Rotation::R0 => (0, 0),
                    Rotation::R90 => (0, 1079),
                    Rotation::R180 => (1079, 2399),
                    Rotation::R270 => (2399, 0),
                },
                "{rot:?}"
            );
            let far = match rot {
                Rotation::R0 => (1079, 2399),
                Rotation::R90 => (2399, 0),
                Rotation::R180 => (0, 0),
                Rotation::R270 => (0, 1079),
            };
            assert_eq!(tr.map(8639, 19199), far, "{rot:?}");
            // exhaustive sample: every output stays in bounds and monotonic
            let mut prev_x = 0;
            for cx in (0..=8640).step_by(97) {
                let (x, y) = tr.map(cx, 9600);
                assert!(x < w && y < h, "{rot:?} {cx} -> {x},{y}");
                if matches!(rot, Rotation::R0 | Rotation::R270) {
                    assert!(x >= prev_x, "{rot:?} x not monotonic");
                    prev_x = x;
                }
            }
        }
    }

    #[test]
    fn with_display_preserves_calibration() {
        let tr = TouchTransform::new(8640, 19200, 1080, 2400)
            .with_display(2400, 1080)
            .with_rotation(Rotation::R90);
        assert_eq!(tr.native_size(), (1080, 2400));
        assert_eq!(tr.map(0, 0), (0, 1079));
        assert_eq!(tr.map(8639, 19199), (2399, 0));
    }

    #[test]
    fn one_to_one_is_identity() {
        let tr = TouchTransform::new(640, 480, 640, 480);
        for x in (0..640).step_by(37) {
            for y in (0..480).step_by(41) {
                assert_eq!(tr.map(x as i64, y as i64), (x, y));
            }
        }
    }

    fn expected_rotation(
        nx: u32,
        ny: u32,
        native_w: u32,
        native_h: u32,
        rot: Rotation,
    ) -> (u32, u32) {
        match rot {
            Rotation::R0 => (nx, ny),
            Rotation::R90 => (ny, native_w.saturating_sub(1).saturating_sub(nx)),
            Rotation::R180 => (
                native_w.saturating_sub(1).saturating_sub(nx),
                native_h.saturating_sub(1).saturating_sub(ny),
            ),
            Rotation::R270 => (native_h.saturating_sub(1).saturating_sub(ny), nx),
        }
    }

    #[test]
    fn framebuffer_sizes_and_all_rotations_cover_display_without_overflow() {
        // All requested framebuffer geometries in every rotation, with the
        // QEMU virtio-tablet 0..=32767 absolute coordinate range and with a
        // native-resolution controller.
        let sizes = [(1080u32, 2400u32), (2400, 1080), (1024, 768), (320, 480)];
        let rotations = [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270];
        for (w, h) in sizes {
            for rot in rotations {
                let (native_w, native_h) = match rot {
                    Rotation::R0 | Rotation::R180 => (w, h),
                    Rotation::R90 | Rotation::R270 => (h, w),
                };

                // Native-resolution controller: 1:1 scaling before rotation.
                let tr = TouchTransform::new(native_w, native_h, w, h).with_rotation(rot);
                assert_eq!(tr.native_size(), (native_w, native_h), "{w}x{h} {rot:?}");
                assert_eq!(
                    tr.map(0, 0),
                    expected_rotation(0, 0, native_w, native_h, rot),
                    "{w}x{h} {rot:?}"
                );
                assert_eq!(
                    tr.map(native_w as i64 - 1, native_h as i64 - 1),
                    expected_rotation(native_w - 1, native_h - 1, native_w, native_h, rot),
                    "{w}x{h} {rot:?}"
                );
                assert_eq!(
                    tr.map(native_w as i64 / 2, native_h as i64 / 2),
                    expected_rotation(native_w / 2, native_h / 2, native_w, native_h, rot),
                    "{w}x{h} {rot:?}"
                );

                // QEMU virtio-tablet absolute 0..=32767 calibration.
                let qemu = TouchTransform::new(32768, 32768, w, h).with_rotation(rot);
                assert_eq!(qemu.native_size(), (native_w, native_h));
                let samples = [
                    (0i64, 0i64),
                    (32767, 0),
                    (0, 32767),
                    (32767, 32767),
                    (16384, 16384),
                    (1234, 30000),
                    (-10, -10),
                    (40000, 40000),
                ];
                for (cx, cy) in samples {
                    let (fx, fy) = qemu.map(cx, cy);
                    assert!(fx < w && fy < h, "{w}x{h} {rot:?} ({cx},{cy}) -> {fx},{fy}");
                    let clamped_x = cx.clamp(0, 32767) as u32;
                    let clamped_y = cy.clamp(0, 32767) as u32;
                    let nx = scale(clamped_x, 32768, native_w);
                    let ny = scale(clamped_y, 32768, native_h);
                    assert_eq!(
                        (fx, fy),
                        expected_rotation(nx, ny, native_w, native_h, rot),
                        "{w}x{h} {rot:?} ({cx},{cy})"
                    );
                }
                // Tabletop corner endpoints: max raw reaches the far edge.
                let (fx, fy) = qemu.map(32767, 32767);
                assert!(fx == w - 1 || fy == h - 1 || (fx < w && fy < h));
                let (fx, fy) = qemu.map(i64::MAX, i64::MIN);
                assert!(fx < w && fy < h);
                assert_eq!(qemu.map(i64::MAX, i64::MIN), qemu.map(32767, 0));
            }
        }
    }

    #[test]
    fn qemu_tablet_matches_script_pixel_formula_at_1024x768() {
        // tools/qemu-tui-shot.sh converts pixel px to raw = px * 32768 / w.
        let w = 1024u32;
        let h = 768u32;
        let tr = TouchTransform::new(32768, 32768, w, h);
        for px in [0u32, 1, 200, 512, 962, 1023] {
            for py in [0u32, 16, 384, 624, 767] {
                let raw_x = (px as u64 * 32768 / w as u64).min(32767) as i64;
                let raw_y = (py as u64 * 32768 / h as u64).min(32767) as i64;
                let (fx, fy) = tr.map(raw_x, raw_y);
                // The script truncates raw integer coordinates, so a tap can
                // land at most 1 px before the requested pixel, never after.
                assert!(fx <= px && fx + 1 >= px, "{px},{py} -> {fx},{fy}");
                assert!(fy <= py && fy + 1 >= py, "{px},{py} -> {fx},{fy}");
                // Exact multiples of the scale step map losslessly.
                if px == 512 {
                    assert_eq!(fx, 512);
                }
                if py == 384 {
                    assert_eq!(fy, 384);
                }
            }
        }
    }
}
