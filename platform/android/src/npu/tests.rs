//! Host tests for the Q8_0-via-i8-blocks adapter.
//!
//! Each test compares the adapter output bit-for-bit with
//! `backend_scalar::Scalar::matvec` on random Q8_0 rows; host tests never
//! execute the dlopen binding.

use backend_api::Timeout;
use compute::{Activation, Backend, GgmlType, WeightMatrix, Q8_0_BLOCK_BYTES, QK};
use mock_accel::{MockAccel, MockConfig, MockFailure, MockI8Capabilities};

use super::{
    q8_0_matvec, AdapterConfig, AdapterCounters, AdapterError, ExecutionSite, FallbackReason,
    I8MatMulBackend,
};

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn f32(&mut self) -> f32 {
        // Deterministic values in [-2.5, 2.5], including zero crossings.
        (self.next_u64() % 10_001) as f32 / 2_000.0 - 2.5
    }
}

fn random_q8_matrix(rows: usize, cols: usize, seed: u64) -> (Vec<f32>, Vec<u8>) {
    let mut rng = Rng::new(seed);
    let f32_weights: Vec<f32> = (0..rows * cols).map(|_| rng.f32()).collect();
    let mut q8 = vec![0u8; rows * cols / QK * Q8_0_BLOCK_BYTES];
    backend_scalar::quantize_row_q8_0(&f32_weights, &mut q8);
    (f32_weights, q8)
}

fn random_activation(cols: usize, seed: u64) -> (Vec<f32>, Vec<u8>) {
    let mut rng = Rng::new(seed);
    let x: Vec<f32> = (0..cols).map(|_| rng.f32()).collect();
    let mut xq = vec![0u8; cols / QK * Q8_0_BLOCK_BYTES];
    backend_scalar::quantize_row_q8_0(&x, &mut xq);
    (x, xq)
}

fn scalar_reference(
    w: &WeightMatrix<'_>,
    x: &[f32],
    xq: &[u8],
    rows: std::ops::Range<usize>,
) -> Vec<f32> {
    let mut out = vec![0f32; rows.len()];
    backend_scalar::Scalar.matvec(
        w,
        &Activation {
            f32: x,
            q8: Some(xq),
            q8_k: None,
        },
        rows,
        &mut out,
    );
    out
}

fn assert_bits_equal(got: &[f32], expected: &[f32]) {
    assert_eq!(got.len(), expected.len());
    for (i, (g, e)) in got.iter().zip(expected).enumerate() {
        assert_eq!(
            g.to_bits(),
            e.to_bits(),
            "output[{i}] differs: got {g} (0x{:08x}) expected {e} (0x{:08x})",
            g.to_bits(),
            e.to_bits()
        );
    }
}

#[test]
fn q8_0_matvec_via_i8_blocks_is_bit_exact_on_random_rows() {
    let cases = [
        (24usize, 64usize, 2usize, 22usize, 11u64),
        (37, 96, 0, 37, 23),
        (41, 128, 5, 39, 37),
        (17, 64, 9, 10, 51),
    ];
    for (rows, cols, row_start, row_end, seed) in cases {
        let (_, wq) = random_q8_matrix(rows, cols, seed);
        let wm = WeightMatrix::new(GgmlType::Q8_0, rows, cols, &wq).unwrap();
        let (x, xq) = random_activation(cols, seed ^ 0xa5a5);
        let mut mock = MockAccel::new(MockConfig::default());
        let mut counters = AdapterCounters::default();
        let expected = scalar_reference(&wm, &x, &xq, row_start..row_end);
        let mut got = vec![0f32; row_end - row_start];
        let outcome = q8_0_matvec(
            &mut mock,
            &AdapterConfig::default(),
            &mut counters,
            &wm,
            &x,
            &xq,
            row_start..row_end,
            &mut got,
        )
        .unwrap();
        assert_eq!(outcome.site, ExecutionSite::Accelerator);
        assert_eq!(outcome.fallback, None);
        assert_eq!(counters.total_ops, 1);
        assert_eq!(counters.backend_ops, 1);
        assert_eq!(counters.fallback_ops, 0);
        assert_eq!(counters.last_fallback, None);
        let nb = cols / QK;
        assert_eq!(counters.accelerator_block_calls as usize, nb);
        assert_eq!(mock.submissions() as usize, nb);
        assert_bits_equal(&got, &expected);
    }
}

#[test]
fn backend_failure_falls_back_explicitly_with_reason() {
    let rows = 11usize;
    let cols = 64usize;
    let (_, wq) = random_q8_matrix(rows, cols, 7);
    let wm = WeightMatrix::new(GgmlType::Q8_0, rows, cols, &wq).unwrap();
    let (x, xq) = random_activation(cols, 9);
    let expected = scalar_reference(&wm, &x, &xq, 0..rows);
    let mut mock = MockAccel::new(MockConfig {
        fail_at_call: Some(1),
        failure: MockFailure::Device,
        ..MockConfig::default()
    });
    let mut counters = AdapterCounters::default();
    let mut got = vec![0f32; rows];
    let outcome = q8_0_matvec(
        &mut mock,
        &AdapterConfig::default(),
        &mut counters,
        &wm,
        &x,
        &xq,
        0..rows,
        &mut got,
    )
    .unwrap();
    let reason = outcome.fallback.expect("fallback reason");
    assert_eq!(outcome.site, ExecutionSite::CpuFallback);
    assert_eq!(
        reason,
        FallbackReason::BackendFailed(backend_api::BackendError::Device(
            "mock-accel injected device failure"
        ))
    );
    assert_eq!(counters.total_ops, 1);
    assert_eq!(counters.backend_ops, 0);
    assert_eq!(counters.fallback_ops, 1);
    assert_eq!(counters.fallback_backend_error, 1);
    assert_eq!(counters.accelerator_block_calls, 1);
    assert_eq!(counters.last_fallback, Some(reason));
    assert_bits_equal(&got, &expected);
}

#[test]
fn completion_failure_falls_back_explicitly_with_reason() {
    let rows = 5usize;
    let cols = 64usize;
    let (_, wq) = random_q8_matrix(rows, cols, 17);
    let wm = WeightMatrix::new(GgmlType::Q8_0, rows, cols, &wq).unwrap();
    let (x, xq) = random_activation(cols, 19);
    let expected = scalar_reference(&wm, &x, &xq, 0..rows);
    let mut mock = MockAccel::new(MockConfig {
        fail_completion_at_call: Some(1),
        failure: MockFailure::OpFailed,
        ..MockConfig::default()
    });
    let mut counters = AdapterCounters::default();
    let mut got = vec![0f32; rows];
    let outcome = q8_0_matvec(
        &mut mock,
        &AdapterConfig::default(),
        &mut counters,
        &wm,
        &x,
        &xq,
        0..rows,
        &mut got,
    )
    .unwrap();
    let reason = outcome.fallback.expect("fallback reason");
    assert_eq!(outcome.site, ExecutionSite::CpuFallback);
    assert_eq!(
        reason,
        FallbackReason::BackendFailed(backend_api::BackendError::OpFailed {
            op: backend_api::OpKind::MatMul,
            op_index: 0
        })
    );
    assert_eq!(counters.fallback_ops, 1);
    assert_eq!(counters.fallback_backend_error, 1);
    assert_eq!(counters.last_fallback, Some(reason));
    assert_bits_equal(&got, &expected);
}

#[test]
fn timeout_falls_back_explicitly_with_reason() {
    let rows = 7usize;
    let cols = 64usize;
    let (_, wq) = random_q8_matrix(rows, cols, 29);
    let wm = WeightMatrix::new(GgmlType::Q8_0, rows, cols, &wq).unwrap();
    let (x, xq) = random_activation(cols, 31);
    let expected = scalar_reference(&wm, &x, &xq, 0..rows);
    let mut mock = MockAccel::new(MockConfig {
        latency_ticks: 100,
        ..MockConfig::default()
    });
    let mut counters = AdapterCounters::default();
    let config = AdapterConfig {
        wait_timeout: Timeout::ticks(5),
        allow_cpu_fallback: true,
    };
    let mut got = vec![0f32; rows];
    let outcome = q8_0_matvec(
        &mut mock,
        &config,
        &mut counters,
        &wm,
        &x,
        &xq,
        0..rows,
        &mut got,
    )
    .unwrap();
    let reason = outcome.fallback.expect("fallback reason");
    assert_eq!(outcome.site, ExecutionSite::CpuFallback);
    assert_eq!(reason, FallbackReason::Timeout { waited_ticks: 5 });
    assert_eq!(counters.total_ops, 1);
    assert_eq!(counters.backend_ops, 0);
    assert_eq!(counters.fallback_ops, 1);
    assert_eq!(counters.fallback_timeout, 1);
    assert_eq!(counters.last_fallback, Some(reason));
    assert_eq!(mock.now_ticks(), 5);
    assert_bits_equal(&got, &expected);
}

#[test]
fn unsupported_and_capability_gaps_fall_back_explicitly() {
    let rows = 9usize;
    let cols = 64usize;
    let (_, wq) = random_q8_matrix(rows, cols, 41);
    let wm = WeightMatrix::new(GgmlType::Q8_0, rows, cols, &wq).unwrap();
    let (x, xq) = random_activation(cols, 43);
    let expected = scalar_reference(&wm, &x, &xq, 0..rows);

    // Unsupported operation.
    let mut mock = MockAccel::new(MockConfig {
        capabilities: MockI8Capabilities {
            supports_matmul_i8_i32: false,
            ..MockI8Capabilities::default()
        },
        ..MockConfig::default()
    });
    let mut counters = AdapterCounters::default();
    let mut got = vec![0f32; rows];
    let outcome = q8_0_matvec(
        &mut mock,
        &AdapterConfig::default(),
        &mut counters,
        &wm,
        &x,
        &xq,
        0..rows,
        &mut got,
    )
    .unwrap();
    assert_eq!(outcome.site, ExecutionSite::CpuFallback);
    assert_eq!(outcome.fallback, Some(FallbackReason::Unsupported));
    assert_eq!(counters.fallback_unsupported, 1);
    assert_eq!(counters.accelerator_block_calls, 0);
    assert_eq!(mock.submissions(), 0);
    assert_bits_equal(&got, &expected);

    // Capability gap: declared max_n is smaller than the requested rows.
    let mut mock = MockAccel::new(MockConfig {
        capabilities: MockI8Capabilities {
            max_n: (rows - 1) as u32,
            ..MockI8Capabilities::default()
        },
        ..MockConfig::default()
    });
    let mut counters = AdapterCounters::default();
    let mut got = vec![0f32; rows];
    let outcome = q8_0_matvec(
        &mut mock,
        &AdapterConfig::default(),
        &mut counters,
        &wm,
        &x,
        &xq,
        0..rows,
        &mut got,
    )
    .unwrap();
    assert_eq!(outcome.site, ExecutionSite::CpuFallback);
    assert_eq!(outcome.fallback, Some(FallbackReason::CapabilityGap));
    assert_eq!(counters.fallback_capability_gap, 1);
    assert_eq!(counters.accelerator_block_calls, 0);
    assert_eq!(mock.submissions(), 0);
    assert_bits_equal(&got, &expected);
}

#[test]
fn fallback_can_be_disabled_and_counters_reset_cleanly() {
    let rows = 4usize;
    let cols = 32usize;
    let (_, wq) = random_q8_matrix(rows, cols, 53);
    let wm = WeightMatrix::new(GgmlType::Q8_0, rows, cols, &wq).unwrap();
    let (x, xq) = random_activation(cols, 59);
    let mut mock = MockAccel::new(MockConfig {
        capabilities: MockI8Capabilities {
            supports_matmul_i8_i32: false,
            ..MockI8Capabilities::default()
        },
        ..MockConfig::default()
    });
    let mut counters = AdapterCounters::default();
    let config = AdapterConfig {
        wait_timeout: Timeout::ticks(1),
        allow_cpu_fallback: false,
    };
    let mut untouched = vec![123.0f32; rows];
    let err = q8_0_matvec(
        &mut mock,
        &config,
        &mut counters,
        &wm,
        &x,
        &xq,
        0..rows,
        &mut untouched,
    )
    .unwrap_err();
    assert_eq!(
        err,
        AdapterError::FallbackDisabled(FallbackReason::Unsupported)
    );
    assert_eq!(counters, AdapterCounters::default());
    assert!(untouched.iter().all(|v| *v == 123.0));
    // The mock trait object also exposes capabilities directly.
    let caps = mock.capabilities();
    assert!(!caps.supports_matmul_i8_i32);
    assert_eq!(caps.max_k, MockI8Capabilities::default().max_k);
}
