#![no_main]
//! Benchmark record parsing (`benchcmp`): arbitrary JSON text must be
//! accepted or rejected without panicking.
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = core::str::from_utf8(data) {
        let _ = benchcmp::Record::from_json_str("fuzz", text);
    }
});
