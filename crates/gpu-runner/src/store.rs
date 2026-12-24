//! The growable things of the runner: `alloc`'s with that feature, else
//! fixed-size ones that refuse what does not fit.

/// Why something was not added to a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full;

#[cfg(feature = "alloc")]
mod imp {
    extern crate alloc;

    pub(crate) use alloc::format as text;
    use alloc::string::String;
    use alloc::vec::Vec;

    use super::Full;

    /// An error message.
    pub type Text = String;
    #[doc(hidden)]
    #[derive(Debug)]
    pub struct Bound<const N: usize>;
    #[doc(hidden)]
    pub trait Lists {
        type Of<T>;
    }
    impl<const N: usize> Lists for Bound<N> {
        type Of<T> = Vec<T>;
    }
    /// Up to `N` values; without `std` the bound is enforced.
    pub type List<T, const N: usize> = <Bound<N> as Lists>::Of<T>;

    pub(crate) fn add<T>(list: &mut Vec<T>, value: T) -> Result<(), Full> {
        list.push(value);
        Ok(())
    }

    /// Exactly `n` copies of `value`.
    pub(crate) fn fill<T: Copy>(list: &mut Vec<T>, n: usize, value: T) -> Result<(), Full> {
        list.clear();
        list.resize(n, value);
        Ok(())
    }
}

#[cfg(not(feature = "alloc"))]
mod imp {
    use core::fmt::Write;

    use super::Full;

    /// Bytes of an error message; a longer one is cut.
    pub const TEXT_BYTES: usize = 160;

    /// An error message in a fixed buffer.
    #[derive(Clone)]
    pub struct Text {
        bytes: [u8; TEXT_BYTES],
        len: usize,
    }

    impl Text {
        pub fn new() -> Text {
            Text {
                bytes: [0; TEXT_BYTES],
                len: 0,
            }
        }

        pub fn as_str(&self) -> &str {
            // Only whole characters are copied in.
            core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
        }
    }

    impl Default for Text {
        fn default() -> Self {
            Text::new()
        }
    }

    impl Write for Text {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            for c in s.chars() {
                let end = self.len + c.len_utf8();
                let Some(at) = self.bytes.get_mut(self.len..end) else {
                    break;
                };
                c.encode_utf8(at);
                self.len = end;
            }
            Ok(())
        }
    }

    impl From<&str> for Text {
        fn from(s: &str) -> Text {
            let mut t = Text::new();
            // Writing to the buffer cannot fail.
            let _ = t.write_str(s);
            t
        }
    }

    impl core::fmt::Display for Text {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            f.write_str(self.as_str())
        }
    }

    impl core::fmt::Debug for Text {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            write!(f, "{:?}", self.as_str())
        }
    }

    impl PartialEq for Text {
        fn eq(&self, other: &Text) -> bool {
            self.as_str() == other.as_str()
        }
    }

    /// Up to `N` values, stored in place.
    #[derive(Clone, Copy, Debug)]
    pub struct List<T: Copy, const N: usize> {
        /// Filled with the first value added.
        items: Option<[T; N]>,
        len: usize,
    }

    impl<T: Copy, const N: usize> List<T, N> {
        pub fn new() -> Self {
            List {
                items: None,
                len: 0,
            }
        }

        pub fn clear(&mut self) {
            self.len = 0;
        }

        pub fn extend_from_slice(&mut self, values: &[T]) -> Result<(), Full> {
            values.iter().try_for_each(|&v| add(self, v))
        }
    }

    impl<T: Copy, const N: usize> Default for List<T, N> {
        fn default() -> Self {
            List::new()
        }
    }

    impl<T: Copy, const N: usize> core::ops::Deref for List<T, N> {
        type Target = [T];
        fn deref(&self) -> &[T] {
            match &self.items {
                Some(items) => &items[..self.len],
                None => &[],
            }
        }
    }

    impl<T: Copy, const N: usize> core::ops::DerefMut for List<T, N> {
        fn deref_mut(&mut self) -> &mut [T] {
            match &mut self.items {
                Some(items) => &mut items[..self.len],
                None => &mut [],
            }
        }
    }

    pub(crate) fn add<T: Copy, const N: usize>(
        list: &mut List<T, N>,
        value: T,
    ) -> Result<(), Full> {
        if list.len == N {
            return Err(Full);
        }
        list.items.get_or_insert([value; N])[list.len] = value;
        list.len += 1;
        Ok(())
    }

    pub(crate) fn fill<T: Copy, const N: usize>(
        list: &mut List<T, N>,
        n: usize,
        value: T,
    ) -> Result<(), Full> {
        if n > N {
            return Err(Full);
        }
        list.items = Some([value; N]);
        list.len = n;
        Ok(())
    }

    macro_rules! text {
        ($($arg:tt)*) => {{
            let mut t = $crate::store::Text::new();
            // Writing to the fixed buffer cannot fail; long text is cut.
            let _ = core::fmt::Write::write_fmt(&mut t, core::format_args!($($arg)*));
            t
        }};
    }
    pub(crate) use text;
}

#[cfg(not(feature = "alloc"))]
pub use imp::TEXT_BYTES;
pub(crate) use imp::{add, fill, text};
pub use imp::{List, Text};
