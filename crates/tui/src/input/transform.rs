//! Controller coordinates -> framebuffer pixel coordinates.
//!
//! `TouchTransform` lives in the small `touch-transform` crate shared with
//! `drivers/input` (H-A4); this module re-exports it so existing
//! `tui::input::transform::TouchTransform` paths stay unchanged.

pub use touch_transform::TouchTransform;
