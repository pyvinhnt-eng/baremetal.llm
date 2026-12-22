//! Bitmap font, Unicode decoding, word-aware wrapping, themes, text grid,
//! dirty-region tracking and drawing primitives.
//! OWNER: Agent B.

pub mod canvas;
pub mod font;
mod font_data;
#[cfg(feature = "cjk")]
mod font_data_cjk;
mod font_data_pc8x8;
pub mod panic;
pub mod text_grid;
pub mod theme;
pub mod utf8;
pub mod wrap;

pub use canvas::{convert_pixel, intersect, Canvas};
pub use font::{BitmapFont, Glyph, GlyphBitmap};
pub use panic::panic_screen;
pub use text_grid::{Cell, TextGrid};
pub use theme::{Theme, ThemeId};
pub use utf8::Utf8Decoder;
pub use wrap::{wrap_line, wrap_text, wrap_to_vec};
