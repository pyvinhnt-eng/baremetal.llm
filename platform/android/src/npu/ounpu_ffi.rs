//! Runtime `dlopen`/`dlsym` binding to the OpenUnifiedNPU C ABI v1.
//!
//! Compiled only with the `npu` cargo feature. There is no cargo dependency
//! on the private OpenUnifiedNPU repository: the caller supplies the path of
//! the OUNPU shared library (`libounpu.so`) built from audited commit
//! [`AUDITED_COMMIT`], and this module also opens the vendor's public
//! `libcdsprpc.so` at run time before creating an `ExplicitBackend`
//! (`qualcomm-hexagon`) runtime. None of this is executed by host tests.
//!
//! Bound symbols (C ABI v1, `crates/ounpu-ffi/include/ounpu.h` at the audited
//! commit):
//! `ounpu_abi_version`, `ounpu_runtime_options_init`, `ounpu_runtime_create`,
//! `ounpu_runtime_destroy`, `ounpu_tensor_create`, `ounpu_tensor_copy_in`,
//! `ounpu_tensor_copy_out`, `ounpu_tensor_destroy`, `ounpu_execute`,
//! `ounpu_error_kind`, `ounpu_error_message`, `ounpu_error_destroy`.

#![allow(dead_code)]

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fmt;
use std::mem::{offset_of, size_of};
use std::ptr;

use backend_api::{BackendError, FenceId, FenceState, Timeout};

use super::{I8MatMulBackend, I8MatMulCapabilities};

/// Audited OpenUnifiedNPU commit whose C ABI v1 is bound here.
pub const AUDITED_COMMIT: &str = "50e5e754f0ceba6d8f3681605f3ac994b91d8ee1";
/// Highest C ABI version this binding understands.
pub const BOUND_ABI_VERSION: u32 = 1;
/// Backend named in OUNPU's `ExplicitBackend` policy (HVX only; HMX is never
/// requested by this adapter).
pub const BACKEND_NAME: &str = "qualcomm-hexagon";
/// Symbols resolved from `libounpu.so` by this binding.
pub const BOUND_SYMBOLS: &[&str] = &[
    "ounpu_abi_version",
    "ounpu_runtime_options_init",
    "ounpu_runtime_create",
    "ounpu_runtime_destroy",
    "ounpu_tensor_create",
    "ounpu_tensor_copy_in",
    "ounpu_tensor_copy_out",
    "ounpu_tensor_destroy",
    "ounpu_execute",
    "ounpu_error_kind",
    "ounpu_error_message",
    "ounpu_error_destroy",
];

type OunpuStatus = i32;
type OunpuRuntime = u64;
type OunpuTensor = u64;
type OunpuReport = u64;
type OunpuError = u64;

const OUNPU_STATUS_OK: i32 = 0;
const OUNPU_DTYPE_I8: i32 = 0;
const OUNPU_POLICY_EXPLICIT_BACKEND: i32 = 4;
const OUNPU_OBJECTIVE_ENERGY: i32 = 0;
const OUNPU_OP_MATMUL_I8_I32: i32 = 1;
const OUNPU_DEFAULT_PREPARED_MEMORY_BUDGET: u64 = 1 << 30;
const OUNPU_MAX_BUFFER_BYTES: u64 = 256 << 20;
const RTLD_NOW: c_int = 2;

/// `ounpu_runtime_options` (C ABI v1, 32 bytes on 64-bit).
#[repr(C)]
#[derive(Clone, Copy)]
struct OunpuRuntimeOptions {
    struct_size: u32,
    abi_version: u32,
    policy: i32,
    objective: i32,
    prepared_memory_budget: u64,
    explicit_backend: *const c_char,
}

/// `ounpu_operation` (C ABI v1, 96 bytes on 64-bit).
#[repr(C)]
#[derive(Clone, Copy)]
struct OunpuOperation {
    kind: i32,
    dims: [u64; 9],
    bits: [u32; 2],
    flags: u32,
}

const _: () = {
    assert!(size_of::<OunpuRuntimeOptions>() == 32);
    assert!(offset_of!(OunpuRuntimeOptions, abi_version) == 4);
    assert!(offset_of!(OunpuRuntimeOptions, policy) == 8);
    assert!(offset_of!(OunpuRuntimeOptions, prepared_memory_budget) == 16);
    assert!(offset_of!(OunpuRuntimeOptions, explicit_backend) == 24);
    assert!(size_of::<OunpuOperation>() == 96);
    assert!(offset_of!(OunpuOperation, kind) == 0);
    assert!(offset_of!(OunpuOperation, dims) == 8);
    assert!(offset_of!(OunpuOperation, bits) == 80);
    assert!(offset_of!(OunpuOperation, flags) == 88);
};

#[cfg_attr(any(target_os = "android", target_os = "linux"), link(name = "dl"))]
unsafe extern "C" {
    fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
    fn dlerror() -> *const c_char;
}

struct DlopenLibrary {
    handle: *mut c_void,
}

impl DlopenLibrary {
    fn open(name: &str) -> Result<Self, String> {
        let c = CString::new(name).map_err(|e| e.to_string())?;
        // SAFETY: `c` is a valid NUL-terminated path for the call; RTLD_NOW
        // is a valid dlopen flag.
        let handle = unsafe { dlopen(c.as_ptr(), RTLD_NOW) };
        if handle.is_null() {
            // SAFETY: dlerror returns a thread-local NUL-terminated string or
            // NULL.
            let msg = unsafe {
                let p = dlerror();
                if p.is_null() {
                    String::from("unknown dlopen error")
                } else {
                    CStr::from_ptr(p).to_string_lossy().into_owned()
                }
            };
            Err(format!("dlopen({name}) failed: {msg}"))
        } else {
            Ok(Self { handle })
        }
    }

    fn symbol(&self, name: &str) -> Result<*mut c_void, String> {
        let c = CString::new(name).map_err(|e| e.to_string())?;
        // SAFETY: dlopen handle is live; c is a valid C string.
        let p = unsafe { dlsym(self.handle, c.as_ptr()) };
        if p.is_null() {
            Err(format!("missing OUNPU C ABI symbol {name}"))
        } else {
            Ok(p)
        }
    }
}

impl Drop for DlopenLibrary {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // SAFETY: handle came from dlopen and is closed exactly once.
            unsafe {
                dlclose(self.handle);
            }
            self.handle = ptr::null_mut();
        }
    }
}

struct Api {
    abi_version: unsafe extern "C" fn() -> u32,
    runtime_options_init: unsafe extern "C" fn(*mut OunpuRuntimeOptions),
    runtime_create: unsafe extern "C" fn(
        *const OunpuRuntimeOptions,
        *mut OunpuRuntime,
        *mut OunpuError,
    ) -> OunpuStatus,
    runtime_destroy: unsafe extern "C" fn(OunpuRuntime),
    tensor_create: unsafe extern "C" fn(
        i32,
        *const usize,
        usize,
        *mut OunpuTensor,
        *mut OunpuError,
    ) -> OunpuStatus,
    tensor_copy_in:
        unsafe extern "C" fn(OunpuTensor, *const c_void, usize, *mut OunpuError) -> OunpuStatus,
    tensor_copy_out: unsafe extern "C" fn(
        OunpuTensor,
        *mut c_void,
        usize,
        *mut usize,
        *mut OunpuError,
    ) -> OunpuStatus,
    tensor_destroy: unsafe extern "C" fn(OunpuTensor),
    execute: unsafe extern "C" fn(
        OunpuRuntime,
        *const OunpuOperation,
        *const OunpuTensor,
        usize,
        *mut OunpuTensor,
        usize,
        *mut usize,
        *mut OunpuReport,
        *mut OunpuError,
    ) -> OunpuStatus,
    error_kind: unsafe extern "C" fn(OunpuError) -> OunpuStatus,
    error_message: unsafe extern "C" fn(OunpuError, *mut c_char, usize, *mut usize) -> OunpuStatus,
    error_destroy: unsafe extern "C" fn(OunpuError),
}

macro_rules! load_fn {
    ($lib:expr, $name:literal, $ty:ty) => {{
        let ptr = $lib.symbol($name)?;
        if size_of::<$ty>() != size_of::<*mut c_void>() {
            return Err(format!(
                "symbol {} has an unexpected function pointer size",
                $name
            ));
        }
        // SAFETY: dlsym returned a non-null symbol; the C ABI v1 header at
        // the audited commit declares this exact signature.
        unsafe { std::mem::transmute::<*mut c_void, $ty>(ptr) }
    }};
}

impl Api {
    unsafe fn load(lib: &DlopenLibrary) -> Result<Self, String> {
        Ok(Self {
            abi_version: load_fn!(lib, "ounpu_abi_version", unsafe extern "C" fn() -> u32),
            runtime_options_init: load_fn!(
                lib,
                "ounpu_runtime_options_init",
                unsafe extern "C" fn(*mut OunpuRuntimeOptions)
            ),
            runtime_create: load_fn!(
                lib,
                "ounpu_runtime_create",
                unsafe extern "C" fn(
                    *const OunpuRuntimeOptions,
                    *mut OunpuRuntime,
                    *mut OunpuError,
                ) -> OunpuStatus
            ),
            runtime_destroy: load_fn!(
                lib,
                "ounpu_runtime_destroy",
                unsafe extern "C" fn(OunpuRuntime)
            ),
            tensor_create: load_fn!(
                lib,
                "ounpu_tensor_create",
                unsafe extern "C" fn(
                    i32,
                    *const usize,
                    usize,
                    *mut OunpuTensor,
                    *mut OunpuError,
                ) -> OunpuStatus
            ),
            tensor_copy_in: load_fn!(
                lib,
                "ounpu_tensor_copy_in",
                unsafe extern "C" fn(
                    OunpuTensor,
                    *const c_void,
                    usize,
                    *mut OunpuError,
                ) -> OunpuStatus
            ),
            tensor_copy_out: load_fn!(
                lib,
                "ounpu_tensor_copy_out",
                unsafe extern "C" fn(
                    OunpuTensor,
                    *mut c_void,
                    usize,
                    *mut usize,
                    *mut OunpuError,
                ) -> OunpuStatus
            ),
            tensor_destroy: load_fn!(
                lib,
                "ounpu_tensor_destroy",
                unsafe extern "C" fn(OunpuTensor)
            ),
            execute: load_fn!(
                lib,
                "ounpu_execute",
                unsafe extern "C" fn(
                    OunpuRuntime,
                    *const OunpuOperation,
                    *const OunpuTensor,
                    usize,
                    *mut OunpuTensor,
                    usize,
                    *mut usize,
                    *mut OunpuReport,
                    *mut OunpuError,
                ) -> OunpuStatus
            ),
            error_kind: load_fn!(
                lib,
                "ounpu_error_kind",
                unsafe extern "C" fn(OunpuError) -> OunpuStatus
            ),
            error_message: load_fn!(
                lib,
                "ounpu_error_message",
                unsafe extern "C" fn(OunpuError, *mut c_char, usize, *mut usize) -> OunpuStatus
            ),
            error_destroy: load_fn!(lib, "ounpu_error_destroy", unsafe extern "C" fn(OunpuError)),
        })
    }
}

/// Formats and destroys an OUNPU error handle.
unsafe fn take_error(api: &Api, err: OunpuError, status: OunpuStatus) -> String {
    if err == 0 {
        return format!("ounpu status {status}");
    }
    // SAFETY: err is a live error handle returned by an OUNPU function.
    let kind = unsafe { (api.error_kind)(err) };
    let mut cap = 256usize;
    let mut needed = 0usize;
    let mut buf = vec![0u8; cap];
    // SAFETY: buffer pointer is valid for cap bytes; needed is writable.
    let mut st = unsafe { (api.error_message)(err, buf.as_mut_ptr().cast(), cap, &mut needed) };
    // P20-A-03: never trust an unbounded length from the library; messages
    // longer than this are truncated instead of resizing to `needed`.
    const MAX_ERROR_MESSAGE_BYTES: usize = 16 * 1024;
    if st == 8 && needed > cap && needed <= MAX_ERROR_MESSAGE_BYTES {
        cap = needed;
        buf.resize(cap, 0);
        // SAFETY: resized buffer is valid for the new cap.
        st = unsafe { (api.error_message)(err, buf.as_mut_ptr().cast(), cap, &mut needed) };
    }
    let msg = if st == OUNPU_STATUS_OK {
        CStr::from_bytes_until_nul(&buf)
            .ok()
            .and_then(|c| c.to_str().ok())
            .unwrap_or("")
            .to_string()
    } else {
        String::new()
    };
    // SAFETY: destroys the error handle exactly once.
    unsafe {
        (api.error_destroy)(err);
    }
    format!("ounpu error kind {kind} status {status}: {msg}")
}

fn map_status(status: OunpuStatus) -> BackendError {
    match status {
        1 | 8 => BackendError::InvalidArgument("ounpu invalid argument"),
        2 => BackendError::UnsupportedCapability("ounpu unsupported"),
        3 => BackendError::Device("ounpu no device"),
        4 => BackendError::Device("ounpu permission denied"),
        5 => BackendError::Device("ounpu backend error"),
        6 => BackendError::Device("ounpu resource exhausted"),
        7 => BackendError::InvalidHandle,
        _ => BackendError::Device("ounpu panic or unknown status"),
    }
}

#[derive(Debug)]
struct DlopenFence {
    output: Vec<i32>,
    released: bool,
}

/// OUNPU C ABI v1 implementation of [`I8MatMulBackend`] for the
/// `qualcomm-hexagon` (HVX) backend. Synchronous: each successful submit
/// returns a fence that is already complete.
pub struct OunpuDlopenBackend {
    api: Api,
    _libounpu: DlopenLibrary,
    _libcdsprpc: DlopenLibrary,
    runtime: OunpuRuntime,
    next_fence: u32,
    fences: Vec<DlopenFence>,
    caps: I8MatMulCapabilities,
}

impl OunpuDlopenBackend {
    /// Opens `libcdsprpc.so` and `libounpu_path`, checks ABI v1 and creates a
    /// runtime pinned to `ExplicitBackend("qualcomm-hexagon")`. Must only be
    /// called on Android (never executed by host tests).
    pub fn open(libounpu_path: &str, prepared_memory_budget: u64) -> Result<Self, String> {
        let libcdsprpc = DlopenLibrary::open("libcdsprpc.so")?;
        let libounpu = DlopenLibrary::open(libounpu_path)?;
        // SAFETY: both libraries are live in this scope.
        let api = unsafe { Api::load(&libounpu)? };
        // SAFETY: ounpu_abi_version has no arguments and no failure path.
        let abi = unsafe { (api.abi_version)() };
        if abi != BOUND_ABI_VERSION {
            return Err(format!(
                "libounpu reports ABI version {abi}; this binding is for ABI v{BOUND_ABI_VERSION}"
            ));
        }
        let mut opts = OunpuRuntimeOptions {
            struct_size: 0,
            abi_version: 0,
            policy: 0,
            objective: 0,
            prepared_memory_budget: OUNPU_DEFAULT_PREPARED_MEMORY_BUDGET,
            explicit_backend: ptr::null(),
        };
        // SAFETY: opts is a valid writable v1 options struct.
        unsafe { (api.runtime_options_init)(&mut opts) };
        opts.policy = OUNPU_POLICY_EXPLICIT_BACKEND;
        opts.objective = OUNPU_OBJECTIVE_ENERGY;
        opts.prepared_memory_budget = if prepared_memory_budget == 0 {
            OUNPU_DEFAULT_PREPARED_MEMORY_BUDGET
        } else {
            prepared_memory_budget
        };
        let backend = CString::new(BACKEND_NAME).expect("backend name has no NUL");
        opts.explicit_backend = backend.as_ptr();
        let mut runtime = 0u64;
        let mut err = 0u64;
        // SAFETY: all pointers are valid for the call; err receives a new
        // error handle only on failure.
        let status = unsafe { (api.runtime_create)(&opts, &mut runtime, &mut err) };
        if status != OUNPU_STATUS_OK {
            // SAFETY: err is an OUNPU error handle (or 0) owned by us.
            let msg = unsafe { take_error(&api, err, status) };
            return Err(msg);
        }
        if runtime == 0 {
            // P20-A-04: success with a zero handle is an ABI violation; do not
            // pass a zero runtime to later calls.
            return Err("ounpu_runtime_create returned OK with a zero runtime handle".into());
        }
        Ok(Self {
            api,
            _libounpu: libounpu,
            _libcdsprpc: libcdsprpc,
            runtime,
            next_fence: 0,
            fences: Vec::new(),
            caps: I8MatMulCapabilities {
                supports_matmul_i8_i32: true,
                max_m: u32::MAX,
                max_k: u32::MAX,
                max_n: u32::MAX,
                max_tensor_bytes: OUNPU_MAX_BUFFER_BYTES,
                asynchronous: false,
            },
        })
    }

    pub fn open_default() -> Result<Self, String> {
        let path = std::env::var("OUNPU_LIBRARY_PATH").unwrap_or_else(|_| "libounpu.so".into());
        Self::open(&path, OUNPU_DEFAULT_PREPARED_MEMORY_BUDGET)
    }

    fn fence(&self, fence: FenceId) -> Result<&DlopenFence, BackendError> {
        if fence.0 == 0 {
            return Err(BackendError::InvalidFence(fence));
        }
        let rec = self
            .fences
            .get(fence.0 as usize - 1)
            .ok_or(BackendError::InvalidFence(fence))?;
        if rec.released {
            return Err(BackendError::InvalidFence(fence));
        }
        Ok(rec)
    }

    unsafe fn create_tensor(
        &self,
        dtype: i32,
        dims: &[usize],
    ) -> Result<OunpuTensor, BackendError> {
        let mut tensor = 0u64;
        let mut err = 0u64;
        // SAFETY: dims is a valid slice; tensor/err are writable out-pointers.
        let status = unsafe {
            (self.api.tensor_create)(dtype, dims.as_ptr(), dims.len(), &mut tensor, &mut err)
        };
        if status != OUNPU_STATUS_OK {
            // SAFETY: err is an OUNPU error handle or 0.
            let _ = unsafe { take_error(&self.api, err, status) };
            return Err(map_status(status));
        }
        if tensor == 0 {
            // P20-A-04: success with a zero handle is an ABI violation.
            return Err(BackendError::InvalidHandle);
        }
        Ok(tensor)
    }

    unsafe fn copy_in(&self, tensor: OunpuTensor, bytes: &[u8]) -> Result<(), BackendError> {
        let mut err = 0u64;
        // SAFETY: tensor is live; bytes pointer is valid for bytes.len().
        let status = unsafe {
            (self.api.tensor_copy_in)(
                tensor,
                bytes.as_ptr().cast::<c_void>(),
                bytes.len(),
                &mut err,
            )
        };
        if status != OUNPU_STATUS_OK {
            // SAFETY: err is an OUNPU error handle or 0.
            let _ = unsafe { take_error(&self.api, err, status) };
            return Err(map_status(status));
        }
        Ok(())
    }
}

impl fmt::Debug for OunpuDlopenBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OunpuDlopenBackend")
            .field("audited_commit", &AUDITED_COMMIT)
            .field("runtime", &self.runtime)
            .field("caps", &self.caps)
            .finish()
    }
}

impl Drop for OunpuDlopenBackend {
    fn drop(&mut self) {
        if self.runtime != 0 {
            // SAFETY: runtime handle was created by ounpu_runtime_create and
            // is destroyed exactly once while the library is still loaded.
            unsafe { (self.api.runtime_destroy)(self.runtime) };
            self.runtime = 0;
        }
    }
}

impl I8MatMulBackend for OunpuDlopenBackend {
    fn capabilities(&self) -> I8MatMulCapabilities {
        self.caps
    }

    fn submit_matmul_i8_i32(
        &mut self,
        m: u32,
        k: u32,
        n: u32,
        a: &[i8],
        b: &[i8],
    ) -> Result<FenceId, BackendError> {
        if m == 0 || k == 0 || n == 0 {
            return Err(BackendError::InvalidArgument(
                "MatMulI8I32 dimensions must be non-zero",
            ));
        }
        let (mu, ku, nu) = (m as usize, k as usize, n as usize);
        let a_len = mu.checked_mul(ku).ok_or(BackendError::ExceedsLimit {
            requested: u64::MAX,
            limit: self.caps.max_tensor_bytes,
        })?;
        let b_len = ku.checked_mul(nu).ok_or(BackendError::ExceedsLimit {
            requested: u64::MAX,
            limit: self.caps.max_tensor_bytes,
        })?;
        let c_len = mu.checked_mul(nu).ok_or(BackendError::ExceedsLimit {
            requested: u64::MAX,
            limit: self.caps.max_tensor_bytes,
        })?;
        let c_bytes = c_len.checked_mul(4).ok_or(BackendError::ExceedsLimit {
            requested: u64::MAX,
            limit: self.caps.max_tensor_bytes,
        })?;
        for requested in [a_len as u64, b_len as u64, c_bytes as u64] {
            if requested > self.caps.max_tensor_bytes {
                return Err(BackendError::ExceedsLimit {
                    requested,
                    limit: self.caps.max_tensor_bytes,
                });
            }
        }
        if a.len() != a_len || b.len() != b_len {
            return Err(BackendError::InvalidArgument(
                "MatMulI8I32 operand length mismatch",
            ));
        }
        // SAFETY: FFI calls below use valid slices/out-pointers and handle
        // cleanup on every error path.
        unsafe {
            let a_tensor = self.create_tensor(OUNPU_DTYPE_I8, &[mu, ku])?;
            let b_tensor = match self.create_tensor(OUNPU_DTYPE_I8, &[ku, nu]) {
                Ok(t) => t,
                Err(e) => {
                    (self.api.tensor_destroy)(a_tensor);
                    return Err(e);
                }
            };
            // SAFETY: i8 bytes have the same representation and length.
            let a_bytes = std::slice::from_raw_parts(a.as_ptr().cast::<u8>(), a.len());
            let b_bytes = std::slice::from_raw_parts(b.as_ptr().cast::<u8>(), b.len());
            if let Err(e) = self.copy_in(a_tensor, a_bytes) {
                (self.api.tensor_destroy)(a_tensor);
                (self.api.tensor_destroy)(b_tensor);
                return Err(e);
            }
            if let Err(e) = self.copy_in(b_tensor, b_bytes) {
                (self.api.tensor_destroy)(a_tensor);
                (self.api.tensor_destroy)(b_tensor);
                return Err(e);
            }
            let op = OunpuOperation {
                kind: OUNPU_OP_MATMUL_I8_I32,
                dims: [m as u64, k as u64, n as u64, 0, 0, 0, 0, 0, 0],
                bits: [0, 0],
                flags: 0,
            };
            let inputs = [a_tensor, b_tensor];
            let mut output = 0u64;
            let mut output_count = 0usize;
            let mut err = 0u64;
            let status = (self.api.execute)(
                self.runtime,
                &op,
                inputs.as_ptr(),
                inputs.len(),
                &mut output,
                1,
                &mut output_count,
                ptr::null_mut(),
                &mut err,
            );
            (self.api.tensor_destroy)(a_tensor);
            (self.api.tensor_destroy)(b_tensor);
            if status != OUNPU_STATUS_OK {
                let _ = take_error(&self.api, err, status);
                if output != 0 {
                    (self.api.tensor_destroy)(output);
                }
                return Err(map_status(status));
            }
            if output_count != 1 || output == 0 {
                let _ = take_error(&self.api, err, 8);
                if output != 0 {
                    (self.api.tensor_destroy)(output);
                }
                return Err(BackendError::InvalidArgument(
                    "ounpu_execute returned no output tensor",
                ));
            }
            let mut out = vec![0i32; c_len];
            let mut needed = 0usize;
            let mut copy_err = 0u64;
            let copy_status = (self.api.tensor_copy_out)(
                output,
                out.as_mut_ptr().cast::<c_void>(),
                c_bytes,
                &mut needed,
                &mut copy_err,
            );
            (self.api.tensor_destroy)(output);
            if copy_status != OUNPU_STATUS_OK {
                let _ = take_error(&self.api, copy_err, copy_status);
                return Err(map_status(copy_status));
            }
            if needed != c_bytes {
                return Err(BackendError::InvalidArgument(
                    "ounpu_tensor_copy_out returned unexpected byte length",
                ));
            }
            self.next_fence = self.next_fence.wrapping_add(1);
            if self.next_fence == 0 {
                self.next_fence = 1;
            }
            self.fences.push(DlopenFence {
                output: out,
                released: false,
            });
            Ok(FenceId(self.next_fence))
        }
    }

    fn poll(&self, fence: FenceId) -> Result<FenceState, BackendError> {
        self.fence(fence)?;
        Ok(FenceState::Complete)
    }

    fn wait(&mut self, fence: FenceId, _timeout: Timeout) -> Result<(), BackendError> {
        self.fence(fence)?;
        Ok(())
    }

    fn read_output(&self, fence: FenceId, out: &mut [i32]) -> Result<(), BackendError> {
        let rec = self.fence(fence)?;
        if out.len() != rec.output.len() {
            return Err(BackendError::InvalidArgument(
                "ounpu output length mismatch",
            ));
        }
        out.copy_from_slice(&rec.output);
        Ok(())
    }

    fn release(&mut self, fence: FenceId) -> Result<(), BackendError> {
        if fence.0 == 0 {
            return Err(BackendError::InvalidFence(fence));
        }
        let rec = self
            .fences
            .get_mut(fence.0 as usize - 1)
            .ok_or(BackendError::InvalidFence(fence))?;
        if rec.released {
            return Err(BackendError::InvalidFence(fence));
        }
        rec.released = true;
        rec.output.clear();
        Ok(())
    }
}
