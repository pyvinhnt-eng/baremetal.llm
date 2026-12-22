//! Random-access byte source abstraction: a `FileStore` file or a slice.

use crate::ModelError;
use alloc::vec::Vec;
use core::fmt;
use storage_api::FileStore;

/// Something with a size that supports `read_at`.
pub trait ReadAt {
    fn size(&mut self) -> Result<u64, ModelError>;
    /// Read up to `buf.len()` bytes at `offset`; 0 means EOF.
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, ModelError>;
}

/// One file inside a `FileStore`.
pub struct FileRead<'a> {
    pub store: &'a mut dyn FileStore,
    pub path: &'a str,
}

impl fmt::Debug for FileRead<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileRead")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl ReadAt for FileRead<'_> {
    fn size(&mut self) -> Result<u64, ModelError> {
        Ok(self.store.size(self.path)?)
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, ModelError> {
        Ok(self.store.read_at(self.path, offset, buf)?)
    }
}

/// An in-memory blob (embedded model).
#[derive(Debug)]
pub struct SliceRead<'a>(pub &'a [u8]);

impl ReadAt for SliceRead<'_> {
    fn size(&mut self) -> Result<u64, ModelError> {
        Ok(self.0.len() as u64)
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, ModelError> {
        let Ok(off) = usize::try_from(offset) else {
            return Ok(0);
        };
        if off >= self.0.len() {
            return Ok(0);
        }
        let n = buf.len().min(self.0.len() - off);
        buf[..n].copy_from_slice(&self.0[off..off + n]);
        Ok(n)
    }
}

/// Read exactly `buf.len()` bytes or fail with `Truncated`.
pub fn read_exact_at(src: &mut dyn ReadAt, offset: u64, buf: &mut [u8]) -> Result<(), ModelError> {
    let mut done = 0usize;
    while done < buf.len() {
        let position = offset
            .checked_add(done as u64)
            .ok_or(ModelError::Truncated)?;
        let n = src.read_at(position, &mut buf[done..])?;
        if n == 0 || n > buf.len() - done {
            return Err(ModelError::Truncated);
        }
        done += n;
    }
    Ok(())
}

pub(crate) fn zeroed(len: usize) -> Result<Vec<u8>, ModelError> {
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(len)
        .map_err(|_| ModelError::AllocFailed { needed: len as u64 })?;
    bytes.resize(len, 0);
    Ok(bytes)
}

/// Buffered, fixed-size read window over a [`ReadAt`] source.
///
/// The buffer is allocated once with a fallible allocation and is never larger
/// than the source file. Small reads are served from memory; a miss refills
/// the window with one read aligned to the window size. The window never grows
/// and supports any access pattern (forward, backward, or crossing windows).
pub struct ReadWindow<'a> {
    src: &'a mut dyn ReadAt,
    buf: Vec<u8>,
    start: u64,
    valid: usize,
    file_size: u64,
}

impl fmt::Debug for ReadWindow<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadWindow")
            .field("file_size", &self.file_size)
            .field("capacity", &self.buf.len())
            .field("start", &self.start)
            .field("valid", &self.valid)
            .finish_non_exhaustive()
    }
}

impl<'a> ReadWindow<'a> {
    /// Allocate a window of at most `max_window` bytes for `src`, bounded by
    /// the file size.
    pub fn new(src: &'a mut dyn ReadAt, max_window: usize) -> Result<Self, ModelError> {
        let file_size = src.size()?;
        let capped = if file_size == 0 {
            0
        } else {
            let want = usize::try_from(file_size).map_or(max_window, |size| size.min(max_window));
            want.max(1)
        };
        let buf = zeroed(capped)?;
        Ok(Self {
            src,
            buf,
            start: 0,
            valid: 0,
            file_size,
        })
    }

    pub fn file_size(&self) -> u64 {
        self.file_size
    }

    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    /// Fill `out` exactly, serving overlapping bytes from the window.
    pub fn read_exact_at(&mut self, offset: u64, out: &mut [u8]) -> Result<(), ModelError> {
        self.read_exact_at_bounded(offset, out, self.file_size)
    }

    /// As [`ReadWindow::read_exact_at`], but refills never extend past
    /// `limit` (clamped up to the requested end and down to the file size).
    /// Used by inspection to keep read-ahead inside the header region.
    pub fn read_exact_at_bounded(
        &mut self,
        offset: u64,
        out: &mut [u8],
        limit: u64,
    ) -> Result<(), ModelError> {
        if out.is_empty() {
            return Ok(());
        }
        let end = offset
            .checked_add(out.len() as u64)
            .ok_or(ModelError::Truncated)?;
        if end > self.file_size {
            return Err(ModelError::Truncated);
        }
        let limit = limit.max(end).min(self.file_size);
        let mut done = 0usize;
        while done < out.len() {
            let pos = offset
                .checked_add(done as u64)
                .ok_or(ModelError::Truncated)?;
            let cached = self.valid != 0
                && pos >= self.start
                && pos < self.start.saturating_add(self.valid as u64);
            if !cached {
                self.refill(pos, limit)?;
            }
            let within = (pos - self.start) as usize;
            let take = (out.len() - done).min(self.valid - within);
            out[done..done + take].copy_from_slice(&self.buf[within..within + take]);
            done += take;
        }
        Ok(())
    }

    fn refill(&mut self, pos: u64, limit: u64) -> Result<(), ModelError> {
        let cap = self.buf.len() as u64;
        if cap == 0 {
            return Err(ModelError::Truncated);
        }
        let aligned = (pos / cap) * cap;
        let max_end = aligned.saturating_add(cap).min(self.file_size).min(limit);
        if max_end <= aligned {
            return Err(ModelError::Truncated);
        }
        if self.valid != 0
            && self.start == aligned
            && self.start.saturating_add(self.valid as u64) <= pos
        {
            let old_end = self.start.saturating_add(self.valid as u64);
            if max_end > old_end {
                let add = (max_end - old_end) as usize;
                read_exact_at(
                    self.src,
                    old_end,
                    &mut self.buf[self.valid..self.valid + add],
                )?;
                self.valid += add;
            }
            return Ok(());
        }
        let len = (max_end - aligned) as usize;
        read_exact_at(self.src, aligned, &mut self.buf[..len])?;
        self.start = aligned;
        self.valid = len;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    struct CountingRead {
        data: Vec<u8>,
        reads: Vec<(u64, usize)>,
    }

    impl ReadAt for CountingRead {
        fn size(&mut self) -> Result<u64, ModelError> {
            Ok(self.data.len() as u64)
        }

        fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, ModelError> {
            let Ok(off) = usize::try_from(offset) else {
                return Ok(0);
            };
            if off >= self.data.len() {
                return Ok(0);
            }
            let n = buf.len().min(self.data.len() - off);
            buf[..n].copy_from_slice(&self.data[off..off + n]);
            self.reads.push((offset, buf.len()));
            Ok(n)
        }
    }

    #[test]
    fn window_serves_small_reads_from_one_aligned_refill() {
        let mut src = CountingRead {
            data: (0..2000u32).map(|i| (i % 251) as u8).collect(),
            reads: Vec::new(),
        };
        let mut b = [0u8; 4];
        {
            let mut window = ReadWindow::new(&mut src, 64).unwrap();
            assert_eq!(window.capacity(), 64);
            window.read_exact_at(3, &mut b).unwrap();
            assert_eq!(b, [3, 4, 5, 6]);
            window.read_exact_at(20, &mut b).unwrap();
            assert_eq!(b, [20, 21, 22, 23]);
            // Backward access within the cached window needs no refill.
            window.read_exact_at(10, &mut b).unwrap();
            assert_eq!(b, [10, 11, 12, 13]);
            // Crossing into the next aligned window triggers exactly one refill.
            window.read_exact_at(62, &mut b).unwrap();
            assert_eq!(b, [62, 63, 64, 65]);
        }
        assert_eq!(src.reads, [(0, 64), (64, 64)]);
    }

    #[test]
    fn window_is_bounded_by_file_size_and_reports_truncation() {
        let mut src = CountingRead {
            data: (0..100u32).map(|i| i as u8).collect(),
            reads: Vec::new(),
        };
        let mut out = [0u8; 100];
        {
            let mut window = ReadWindow::new(&mut src, usize::MAX).unwrap();
            assert_eq!(window.capacity(), 100);
            assert_eq!(window.file_size(), 100);
            window.read_exact_at(0, &mut out).unwrap();
            assert_eq!(
                window.read_exact_at(101, &mut [0u8; 1]),
                Err(ModelError::Truncated)
            );
            assert_eq!(
                window.read_exact_at(99, &mut [0u8; 2]),
                Err(ModelError::Truncated)
            );
        }
        assert_eq!(out[99], 99);
        assert_eq!(src.reads, [(0, 100)]);
    }

    #[test]
    fn window_handles_empty_file_and_large_request_across_windows() {
        let mut empty = CountingRead {
            data: Vec::new(),
            reads: Vec::new(),
        };
        {
            let mut window = ReadWindow::new(&mut empty, 64).unwrap();
            assert_eq!(window.capacity(), 0);
            assert_eq!(
                window.read_exact_at(0, &mut [0u8; 1]),
                Err(ModelError::Truncated)
            );
        }
        assert!(empty.reads.is_empty());

        let data: Vec<u8> = (0..300u32).map(|i| (i % 253) as u8).collect();
        let mut src = CountingRead {
            data: data.clone(),
            reads: Vec::new(),
        };
        let mut out = [0u8; 200];
        {
            let mut window = ReadWindow::new(&mut src, 64).unwrap();
            window.read_exact_at(50, &mut out).unwrap();
        }
        assert_eq!(&out[..], &data[50..250]);
        assert_eq!(src.reads.len(), 4);
    }

    #[test]
    fn window_crosses_64k_boundary_and_never_reads_past_eof() {
        const WINDOW: usize = 64 * 1024;
        // Size is deliberately not a multiple of the 64 KiB window.
        const SIZE: usize = 2 * WINDOW + 12_345;
        let data: Vec<u8> = (0..SIZE)
            .map(|i| (i.wrapping_mul(29) ^ (i >> 7)) as u8)
            .collect();

        struct EofCheckingRead {
            data: Vec<u8>,
            reads: Vec<(u64, usize)>,
        }
        impl ReadAt for EofCheckingRead {
            fn size(&mut self) -> Result<u64, ModelError> {
                Ok(self.data.len() as u64)
            }
            fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, ModelError> {
                let off = usize::try_from(offset).unwrap();
                assert!(off <= self.data.len());
                assert!(
                    off + buf.len() <= self.data.len(),
                    "window read [{off}, {}) past EOF {}",
                    off + buf.len(),
                    self.data.len()
                );
                let n = buf.len().min(self.data.len() - off);
                buf[..n].copy_from_slice(&self.data[off..off + n]);
                self.reads.push((offset, buf.len()));
                Ok(n)
            }
        }

        let mut src = EofCheckingRead {
            data: data.clone(),
            reads: Vec::new(),
        };
        {
            let mut window = ReadWindow::new(&mut src, WINDOW).unwrap();
            assert_eq!(window.capacity(), WINDOW);
            assert_eq!(window.file_size(), SIZE as u64);

            // A read that crosses the first 64 KiB window boundary.
            let mut cross = vec![0u8; 64];
            window
                .read_exact_at(WINDOW as u64 - 13, &mut cross)
                .unwrap();
            assert_eq!(
                &cross[..],
                &data[WINDOW as u64 as usize - 13..WINDOW + 64 - 13]
            );

            // Whole tail from the last full window into the partial final one.
            let tail_start = 2 * WINDOW - 17;
            let mut tail = vec![0u8; SIZE - tail_start];
            window.read_exact_at(tail_start as u64, &mut tail).unwrap();
            assert_eq!(&tail[..], &data[tail_start..SIZE]);

            // The last byte is readable; anything past EOF is refused and
            // never reaches the source or returns bytes from beyond EOF.
            let mut last = [0u8; 1];
            window.read_exact_at(SIZE as u64 - 1, &mut last).unwrap();
            assert_eq!(last[0], data[SIZE - 1]);
            assert_eq!(
                window.read_exact_at(SIZE as u64 - 4, &mut [0u8; 5]),
                Err(ModelError::Truncated)
            );
            assert_eq!(
                window.read_exact_at(SIZE as u64, &mut [0u8; 1]),
                Err(ModelError::Truncated)
            );
            assert_eq!(
                window.read_exact_at(SIZE as u64 + 100, &mut [0u8; 4]),
                Err(ModelError::Truncated)
            );
            assert_eq!(
                window.read_exact_at(u64::MAX, &mut [0u8; 2]),
                Err(ModelError::Truncated)
            );
        }
        // Three refills total; the final one was clamped to the exact EOF,
        // and no refill (nor rejected read) ever asked for bytes past EOF.
        assert!(src
            .reads
            .iter()
            .all(|&(offset, len)| offset as usize + len <= SIZE));
        assert_eq!(
            src.reads,
            [
                (0, WINDOW),
                (WINDOW as u64, WINDOW),
                (2 * WINDOW as u64, 12_345)
            ]
        );
    }

    #[test]
    fn bounded_window_never_refills_past_the_limit() {
        let data: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
        let mut src = CountingRead {
            data: data.clone(),
            reads: Vec::new(),
        };
        let mut out = [0u8; 4];
        {
            let mut window = ReadWindow::new(&mut src, 64).unwrap();
            window.read_exact_at_bounded(3, &mut out, 20).unwrap();
            assert_eq!(&out[..], &data[3..7]);
            window.read_exact_at_bounded(18, &mut out, 22).unwrap();
            assert_eq!(&out[..], &data[18..22]);
            // A later read past the first limit extends from the cached end.
            window.read_exact_at_bounded(60, &mut out, 64).unwrap();
            assert_eq!(&out[..], &data[60..64]);
        }
        assert_eq!(src.reads, [(0, 20), (20, 2), (22, 42)]);
    }

    struct HugeFileStore {
        size: u64,
    }

    impl storage_api::FileStore for HugeFileStore {
        fn info(&mut self) -> storage_api::StoreInfo {
            storage_api::StoreInfo {
                total_bytes: Some(self.size),
                free_bytes: None,
                read_only: true,
            }
        }

        fn list(
            &mut self,
            _dir: &str,
        ) -> Result<Vec<storage_api::DirEntry>, storage_api::StorageError> {
            Ok(Vec::new())
        }

        fn size(&mut self, path: &str) -> Result<u64, storage_api::StorageError> {
            if path == "huge.bin" {
                Ok(self.size)
            } else {
                Err(storage_api::StorageError::NotFound)
            }
        }

        fn read_at(
            &mut self,
            path: &str,
            offset: u64,
            buf: &mut [u8],
        ) -> Result<usize, storage_api::StorageError> {
            if path != "huge.bin" {
                return Err(storage_api::StorageError::NotFound);
            }
            if offset >= self.size {
                return Ok(0);
            }
            let avail = self.size - offset;
            let n = (buf.len() as u64).min(avail) as usize;
            for (i, b) in buf[..n].iter_mut().enumerate() {
                *b = (offset.wrapping_add(i as u64) & 0xff) as u8;
            }
            Ok(n)
        }

        fn write_atomic(
            &mut self,
            _path: &str,
            _data: &[u8],
        ) -> Result<(), storage_api::StorageError> {
            Err(storage_api::StorageError::ReadOnly)
        }

        fn remove(&mut self, _path: &str) -> Result<(), storage_api::StorageError> {
            Err(storage_api::StorageError::ReadOnly)
        }

        fn create_dir_all(&mut self, _dir: &str) -> Result<(), storage_api::StorageError> {
            Err(storage_api::StorageError::ReadOnly)
        }
    }

    #[test]
    fn window_handles_synthetic_file_size_near_u64_max_without_overflow() {
        let size = u64::MAX - 10;
        let mut store = HugeFileStore { size };
        let mut tail = [0u8; 8];
        let mut cross = [0u8; 16];
        {
            let mut src = FileRead {
                store: &mut store,
                path: "huge.bin",
            };
            let mut window = ReadWindow::new(&mut src, 64).unwrap();
            assert_eq!(window.file_size(), size);
            assert_eq!(window.capacity(), 64);

            // The last window is aligned near u64::MAX; its end clamps to the
            // file size instead of overflowing.
            window.read_exact_at(size - 8, &mut tail).unwrap();
            window.read_exact_at(size - 16, &mut cross).unwrap();
            let mut last = [0u8; 1];
            window.read_exact_at(size - 1, &mut last).unwrap();
            assert_eq!(last[0], ((size - 1) & 0xff) as u8);

            // Reads past EOF or with an overflowing end are typed errors.
            assert_eq!(
                window.read_exact_at(size, &mut [0u8; 1]),
                Err(ModelError::Truncated)
            );
            assert_eq!(
                window.read_exact_at(size - 1, &mut [0u8; 2]),
                Err(ModelError::Truncated)
            );
            assert_eq!(
                window.read_exact_at(u64::MAX, &mut [0u8; 2]),
                Err(ModelError::Truncated)
            );
            assert_eq!(
                window.read_exact_at_bounded(size - 8, &mut [0u8; 8], size),
                Ok(())
            );
        }
        for (i, b) in tail.iter().enumerate() {
            assert_eq!(*b, ((size - 8 + i as u64) & 0xff) as u8);
        }
        for (i, b) in cross.iter().enumerate() {
            assert_eq!(*b, ((size - 16 + i as u64) & 0xff) as u8);
        }
    }
}
