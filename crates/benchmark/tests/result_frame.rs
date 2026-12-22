//! Host-side verification of the result framing shared with the kernel
//! serial ResultSink and `tools/qemu-extract-results.py`.

use benchmark::result_frame::{crc32, encode, FrameError};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "bmllm-result-frame-{}-{}-{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn host_extractor_verifies_and_rejects_corrupt_frames() {
    let data = br#"{"schema_version":1,"device":"synthetic-frame-test","runs":[]}"#;
    let frame = encode("benchmark.json", data).unwrap();
    // Serial consoles commonly translate LF to CRLF and interleave boot logs.
    let log_text = format!(
        "BMLLM: boot noise\r\n{}BMLLM: trailing noise\r\n",
        frame.replace('\n', "\r\n")
    );
    let root = repo_root();
    let script = root.join("tools/qemu-extract-results.py");
    let dir = temp_dir("ok");
    let log = dir.join("serial.log");
    let out = dir.join("benchmark.json");
    std::fs::write(&log, &log_text).unwrap();
    let result = Command::new("python3")
        .arg(&script)
        .arg(&log)
        .arg("--out-dir")
        .arg(&dir)
        .arg("--out-file")
        .arg(&out)
        .output()
        .expect("python3 should be available to run the host extractor");
    assert!(
        result.status.success(),
        "extractor failed: {}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(std::fs::read(&out).unwrap(), data);
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(stdout.contains(&format!("crc32=0x{:08x}", crc32(data))));

    // Corrupt one payload byte but keep the header CRC: extraction must fail
    // and must not write a file.
    let mut lines: Vec<String> = frame.lines().map(String::from).collect();
    let payload_idx = lines
        .iter()
        .position(|l| !l.starts_with("BMLLM-RESULT-"))
        .unwrap();
    let mut payload = lines[payload_idx].clone().into_bytes();
    let first = payload[0];
    payload[0] = if first == b'A' { b'B' } else { b'A' };
    lines[payload_idx] = String::from_utf8(payload).unwrap();
    let corrupt_log = dir.join("corrupt.log");
    std::fs::write(&corrupt_log, lines.join("\n")).unwrap();
    let bad_out = dir.join("should-not-exist.json");
    let bad = Command::new("python3")
        .arg(&script)
        .arg(&corrupt_log)
        .arg("--out-dir")
        .arg(&dir)
        .arg("--out-file")
        .arg(&bad_out)
        .output()
        .expect("python3 should be available");
    assert!(!bad.status.success(), "corrupt frame must be rejected");
    assert!(!bad_out.exists());

    // Corrupt header length: extraction must fail too.
    let wrong_len = frame.replacen("len=", "len=9", 1);
    let wrong_log = dir.join("wrong-len.log");
    std::fs::write(&wrong_log, wrong_len).unwrap();
    let bad2 = Command::new("python3")
        .arg(&script)
        .arg(&wrong_log)
        .arg("--out-dir")
        .arg(&dir)
        .output()
        .expect("python3 should be available");
    assert!(!bad2.status.success(), "wrong length must be rejected");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn extractor_records_boot_image_hash_in_schema_v2_record() {
    let data = br#"{"schema_version":2,"device":"synthetic-frame-test","boot_env":"qemu-virt","runs":[],"provenance":{"boot_image_sha256":{"status":"unavailable","reason":"not provided"}}}"#;
    let frame = encode("benchmark.json", data).unwrap();
    let dir = temp_dir("boot-image");
    let log = dir.join("serial.log");
    let out = dir.join("benchmark.json");
    let image = dir.join("Image");
    std::fs::write(&log, &frame).unwrap();
    std::fs::write(&image, b"synthetic boot image bytes").unwrap();
    let result = Command::new("python3")
        .arg(repo_root().join("tools/qemu-extract-results.py"))
        .arg(&log)
        .arg("--out-dir")
        .arg(&dir)
        .arg("--out-file")
        .arg(&out)
        .arg("--boot-image")
        .arg(&image)
        .output()
        .expect("python3 should be available");
    assert!(
        result.status.success(),
        "extractor failed: {}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let extracted = std::fs::read_to_string(&out).unwrap();
    let expected =
        benchmark::sha256::hex(&benchmark::sha256::sha256(b"synthetic boot image bytes"));
    assert!(
        extracted.contains(&format!(
            "\"boot_image_sha256\":{{\"status\":\"measured\",\"value\":\"{expected}\"}}"
        )),
        "{extracted}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn encoding_rejects_invalid_names() {
    assert_eq!(encode("../escape", b"x"), Err(FrameError::InvalidName));
    let frame = encode("ok-name_1.json", b"hello").unwrap();
    assert!(frame.contains("len=5 crc32=0x3610a686"));
}
