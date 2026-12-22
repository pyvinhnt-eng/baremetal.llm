//! Adapter-trait implementation for the host-only `mock-accel` crate.

use backend_api::{BackendError, FenceId, FenceState, Timeout};
use mock_accel::MockAccel;

use super::{I8MatMulBackend, I8MatMulCapabilities};

impl I8MatMulBackend for MockAccel {
    fn capabilities(&self) -> I8MatMulCapabilities {
        let caps = self.i8_capabilities();
        I8MatMulCapabilities {
            supports_matmul_i8_i32: caps.supports_matmul_i8_i32,
            max_m: caps.max_m,
            max_k: caps.max_k,
            max_n: caps.max_n,
            max_tensor_bytes: caps.max_tensor_bytes,
            asynchronous: caps.asynchronous,
        }
    }

    fn submit_matmul_i8_i32(
        &mut self,
        m: u32,
        k: u32,
        n: u32,
        a: &[i8],
        b: &[i8],
    ) -> Result<FenceId, BackendError> {
        MockAccel::submit_matmul_i8_i32(self, m, k, n, a, b)
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        MockAccel::poll_fence(self, fence)
    }

    fn wait(&mut self, fence: FenceId, timeout: Timeout) -> Result<(), BackendError> {
        MockAccel::wait_fence(self, fence, timeout)
    }

    fn read_output(&self, fence: FenceId, out: &mut [i32]) -> Result<(), BackendError> {
        MockAccel::read_output(self, fence, out)
    }

    fn release(&mut self, fence: FenceId) -> Result<(), BackendError> {
        MockAccel::release_fence(self, fence)
    }
}
