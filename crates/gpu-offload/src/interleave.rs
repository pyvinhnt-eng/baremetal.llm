//! The CPU's own interleaved (`Q4_0x4` / `Q8_0x4`) copy of the rows of a
//! `Q4_0` or `Q8_0` matrix that it computes. The GPU, the file and the matrix
//! the engine holds keep the plain layout, so matrices are still recognised by
//! their address, `--gpu-check` still has the file's rows, and dropped pages
//! still read back as what they were. `docs/phase27/Q4X4.md`.

use alloc::vec::Vec;

use compute::{GgmlType, WeightMatrix};

/// The interleaved layouts work on groups of this many rows.
const GROUP: usize = 4;

/// Rows `first ..` of a matrix, interleaved.
pub(crate) struct Interleaved {
    pub(crate) first: usize,
    ty: GgmlType,
    rows: usize,
    cols: usize,
    data: Vec<u8>,
}

impl Interleaved {
    /// A copy of rows `first ..` of `w`, `first` rounded down to a group.
    /// `None`: no layout for this matrix, or no whole group to copy.
    pub(crate) fn new(
        w: &WeightMatrix<'_>,
        first: usize,
    ) -> Result<Option<Interleaved>, alloc::string::String> {
        let ty = match w.ty() {
            GgmlType::Q4_0 => GgmlType::Q4_0x4,
            GgmlType::Q8_0 => GgmlType::Q8_0x4,
            _ => return Ok(None),
        };
        let first = first / GROUP * GROUP;
        if w.first_held() > 0 || first + GROUP > w.rows() {
            return Ok(None);
        }
        let (rows, cols) = (w.rows() - first, w.cols());
        let plain = &w.data()[first * w.row_bytes()..];
        let oom = || alloc::format!("no memory for a {} byte CPU copy", plain.len());
        let mut data = Vec::new();
        data.try_reserve_exact(plain.len()).map_err(|_| oom())?;
        data.extend_from_slice(plain);
        let scratch_len = GROUP * w.row_bytes();
        let mut scratch = Vec::new();
        scratch.try_reserve_exact(scratch_len).map_err(|_| oom())?;
        scratch.resize(scratch_len, 0);
        let repack = if ty == GgmlType::Q4_0x4 {
            compute::repack_q4_0x4
        } else {
            compute::repack_q8_0x4
        };
        if !repack(&mut data, rows, cols, 0..rows / GROUP, &mut scratch) {
            return Ok(None);
        }
        Ok(Some(Interleaved {
            first,
            ty,
            rows,
            cols,
            data,
        }))
    }

    /// The copied rows as a matrix of their own: row 0 is row `first`.
    pub(crate) fn matrix(&self) -> Option<WeightMatrix<'_>> {
        WeightMatrix::new(self.ty, self.rows, self.cols, &self.data)
    }

    pub(crate) fn bytes(&self) -> usize {
        self.data.len()
    }
}
