//! `TQ1_0` ternary weights against already-rotated `Q8_K` activation rows.
//!
//! This is a separate contract from [`crate::capabilities::MatMulActivation`]:
//! the activations are GGML `Q8_K` blocks the engine has already quantized (and,
//! for a rotated model, rotated before quantizing). A backend applies no
//! rotation and no requantization. The reference arithmetic is bit-exact:
//! binary32, no FMA, blocks in order, `acc += (isum as f32) * (dw * dx)`.
//!
//! A backend is offered this work only if
//! [`crate::AcceleratorBackend::tq1_q8_k`] returns true.

use crate::buffer::{BackendError, TensorHandle};
use crate::capabilities::Capabilities;
use compute::{Q8_K_BLOCK_BYTES, QK_K, TQ1_0_BLOCK_BYTES};

/// One `TQ1_0` weight matrix to prepare for `Q8_K` activations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tq1Q8KWeight {
    pub rows: u32,
    /// Activation width; a multiple of 256.
    pub cols: u32,
    /// `rows * cols / 256 * 54`.
    pub source_len_bytes: u64,
}

impl Tq1Q8KWeight {
    /// Structural shape checks against `caps`, with no allocation.
    pub fn validate_for(&self, caps: &Capabilities) -> Result<(), BackendError> {
        if self.rows == 0 || self.cols == 0 || !(self.cols as usize).is_multiple_of(QK_K) {
            return Err(BackendError::InvalidArgument(
                "TQ1_0 width must be a non-zero multiple of 256",
            ));
        }
        if self.rows > caps.max_dim || self.cols > caps.max_dim {
            return Err(BackendError::ExceedsLimit {
                requested: u64::from(self.rows.max(self.cols)),
                limit: u64::from(caps.max_dim),
            });
        }
        let expected = u64::from(self.rows)
            .checked_mul(u64::from(self.cols) / QK_K as u64)
            .and_then(|blocks| blocks.checked_mul(TQ1_0_BLOCK_BYTES as u64));
        if expected != Some(self.source_len_bytes) {
            return Err(BackendError::InvalidArgument(
                "TQ1_0 source length does not match its shape",
            ));
        }
        Ok(())
    }
}

/// `out[t * rows + r] = dot(weight row r, activation row t)` as binary32.
///
/// `activations` holds `tokens` rows of `cols / 256` `Q8_K` blocks. It is only
/// borrowed for the duration of the submit call; a backend must not retain it.
/// `out` is a device buffer of at least `tokens * rows * 4` bytes.
#[derive(Clone, Copy, Debug)]
pub struct Tq1Q8KMatmul<'a> {
    pub weight: TensorHandle,
    pub rows: u32,
    pub cols: u32,
    pub tokens: u32,
    pub activations: &'a [u8],
    pub out: TensorHandle,
}

impl Tq1Q8KMatmul<'_> {
    /// Checks that the slice and output handle match the shape.
    pub fn validate(&self) -> Result<(), BackendError> {
        if self.rows == 0
            || self.tokens == 0
            || self.cols == 0
            || !(self.cols as usize).is_multiple_of(QK_K)
        {
            return Err(BackendError::InvalidArgument("invalid TQ1_0 matmul shape"));
        }
        let input = u64::from(self.tokens)
            .checked_mul(u64::from(self.cols) / QK_K as u64)
            .and_then(|blocks| blocks.checked_mul(Q8_K_BLOCK_BYTES as u64));
        if input != Some(self.activations.len() as u64) {
            return Err(BackendError::InvalidArgument(
                "Q8_K activation length does not match the shape",
            ));
        }
        let output = u64::from(self.tokens)
            .checked_mul(u64::from(self.rows))
            .and_then(|values| values.checked_mul(4));
        if output.is_none_or(|bytes| bytes > self.out.len_bytes) {
            return Err(BackendError::InvalidArgument("output buffer is too small"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AcceleratorBackend;

    #[test]
    fn a_backend_declares_nothing_by_default() {
        let mut cpu = crate::ScalarAdapter::new(backend_scalar::Scalar);
        let request = Tq1Q8KWeight {
            rows: 1,
            cols: 256,
            source_len_bytes: 54,
        };
        assert!(!cpu.tq1_q8_k());
        assert!(cpu.tq1_q8_k_weight_bytes(&request).is_err());
        assert!(cpu.prepare_tq1_q8_k_weight(&request, &[0; 54]).is_err());
    }

    #[test]
    fn weight_shapes_are_checked() {
        let caps = Capabilities::cpu_reference("cpu", 1 << 20, 1 << 16);
        let of = |rows, cols, source_len_bytes| {
            Tq1Q8KWeight {
                rows,
                cols,
                source_len_bytes,
            }
            .validate_for(&caps)
        };
        assert_eq!(of(3, 512, 3 * 2 * 54), Ok(()));
        for bad in [of(0, 256, 0), of(1, 0, 0), of(1, 32, 54), of(1, 256, 55)] {
            assert!(matches!(bad, Err(BackendError::InvalidArgument(_))));
        }
        assert!(matches!(
            of(1 << 17, 256, (1 << 17) * 54),
            Err(BackendError::ExceedsLimit { .. })
        ));
    }
}
