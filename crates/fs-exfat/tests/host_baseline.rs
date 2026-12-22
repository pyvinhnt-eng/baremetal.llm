use std::fs;
use std::path::PathBuf;

use block_device::MemBlockDevice;
use fs_exfat::ExFat;
use model_store::{inspect_file, InspectLimits};
use storage_api::{FileStore, IoStats};

const MIB: usize = 1024 * 1024;
const CHUNK: usize = 64 * 1024;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bmllm-{name}-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn payload(size: usize) -> Vec<u8> {
    (0..size)
        .map(|i| (i.wrapping_mul(37) ^ (i >> 8)) as u8)
        .collect()
}

fn push_str(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(&(value.len() as u64).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}

fn push_kv_str(out: &mut Vec<u8>, key: &str, value: &str) {
    push_str(out, key);
    out.extend_from_slice(&8u32.to_le_bytes());
    push_str(out, value);
}

fn push_kv_u32(out: &mut Vec<u8>, key: &str, value: u32) {
    push_str(out, key);
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_kv_str_array(out: &mut Vec<u8>, key: &str, values: &[&str]) {
    push_str(out, key);
    out.extend_from_slice(&9u32.to_le_bytes());
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(values.len() as u64).to_le_bytes());
    for value in values {
        push_str(out, value);
    }
}

/// A small valid llama GGUF (two F32 tensors, 64-token vocabulary).
fn tiny_gguf() -> Vec<u8> {
    let mut meta = Vec::new();
    push_kv_str(&mut meta, "general.architecture", "llama");
    push_kv_str(&mut meta, "general.name", "baseline-tiny");
    push_kv_str(&mut meta, "tokenizer.ggml.model", "llama");
    let tokens: Vec<String> = (0..64).map(|i| format!("t{i}")).collect();
    let token_refs: Vec<&str> = tokens.iter().map(String::as_str).collect();
    push_kv_str_array(&mut meta, "tokenizer.ggml.tokens", &token_refs);
    push_kv_u32(&mut meta, "llama.embedding_length", 8);
    push_kv_u32(&mut meta, "llama.block_count", 2);
    push_kv_u32(&mut meta, "llama.context_length", 32);
    push_kv_u32(&mut meta, "llama.attention.head_count", 2);
    let kv_count = 8u64;

    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&2u64.to_le_bytes()); // tensors
    out.extend_from_slice(&kv_count.to_le_bytes());
    out.extend_from_slice(&meta);

    push_str(&mut out, "token_embd.weight");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&8u64.to_le_bytes());
    out.extend_from_slice(&64u64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // F32
    out.extend_from_slice(&0u64.to_le_bytes());

    push_str(&mut out, "output_norm.weight");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&8u64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // F32
    out.extend_from_slice(&2048u64.to_le_bytes());

    while out.len() % 32 != 0 {
        out.push(0);
    }
    out.resize(out.len() + 2080, 0);
    out
}

fn stats_diff(after: IoStats, before: IoStats) -> IoStats {
    IoStats {
        requests: after.requests.saturating_sub(before.requests),
        bytes: after.bytes.saturating_sub(before.bytes),
        read_calls: after.read_calls.saturating_sub(before.read_calls),
        max_request_bytes: after.max_request_bytes,
        cache_hits: after.cache_hits.saturating_sub(before.cache_hits),
        cache_misses: after.cache_misses.saturating_sub(before.cache_misses),
        ns: after.ns.saturating_sub(before.ns),
    }
}

fn read_sequential(store: &mut dyn FileStore, path: &str, expected: &[u8]) -> IoStats {
    let before = store.io_stats().expect("store exposes IoStats");
    let mut buf = vec![0u8; CHUNK];
    let mut offset = 0usize;
    let mut calls = 0u64;
    while offset < expected.len() {
        let want = (expected.len() - offset).min(CHUNK);
        let n = store
            .read_at(path, offset as u64, &mut buf[..want])
            .unwrap();
        assert_eq!(n, want);
        assert_eq!(&buf[..n], &expected[offset..offset + n], "offset {offset}");
        offset += n;
        calls += 1;
    }
    assert_eq!(calls, (4 * MIB / CHUNK) as u64);
    let after = store.io_stats().unwrap();
    let delta = stats_diff(after, before);
    assert_eq!(delta.read_calls, calls);
    assert!(delta.requests > 0);
    assert!(delta.bytes >= 4 * MIB as u64);
    delta
}

fn run_inspect(store: &mut dyn FileStore, gguf: &[u8]) -> (IoStats, Option<String>) {
    let before = store.io_stats().unwrap();
    let info = inspect_file(store, "models/tiny.gguf", &InspectLimits::default()).unwrap();
    let after = store.io_stats().expect("store exposes IoStats");
    let delta = stats_diff(after, before);
    assert!(delta.read_calls > 0);
    assert!(delta.requests > 0);
    let _ = gguf;
    (delta, info.arch)
}

#[test]
fn host_baseline_reads_and_gguf_inspect_print_io_stats() {
    let dir = temp_dir("fs-exfat-baseline");
    let payload_path = dir.join("payload.bin");
    let payload_bytes = payload(4 * MIB);
    fs::write(&payload_path, &payload_bytes).unwrap();
    let gguf_path = dir.join("tiny.gguf");
    let gguf = tiny_gguf();
    fs::write(&gguf_path, &gguf).unwrap();
    let image = dir.join("disk.raw");
    let files = vec![
        (payload_path.clone(), "models/contiguous.bin".to_string()),
        (payload_path.clone(), "models/fragmented.bin".to_string()),
        (gguf_path.clone(), "models/tiny.gguf".to_string()),
    ];
    mkdisk::build_exfat_image_with_fragmented(&image, Some(40), &files, &["models/fragmented.bin"])
        .unwrap();
    let mut bytes = fs::read(&image).unwrap();
    let mut store = ExFat::mount(MemBlockDevice::new(&mut bytes, 512)).unwrap();

    let mount_stats = store.io_stats().expect("store exposes IoStats");
    println!("exFAT mount: {mount_stats:?}");
    assert!(mount_stats.requests > 0);
    assert_eq!(mount_stats.read_calls, 0);

    // Phase order keeps max_request_bytes nondecreasing so the cumulative
    // maximum printed with each delta is that phase's actual maximum.
    let (inspect_stats, arch) = run_inspect(&mut store, &gguf);
    println!(
        "exFAT model-store inspect tiny.gguf ({} bytes, arch={arch:?}): {inspect_stats:?}",
        gguf.len()
    );
    assert_eq!(arch.as_deref(), Some("llama"));
    let fragmented = read_sequential(&mut store, "models/fragmented.bin", &payload_bytes);
    println!("exFAT fragmented 4 MiB in 64 KiB read_at calls: {fragmented:?}");
    let contiguous = read_sequential(&mut store, "models/contiguous.bin", &payload_bytes);
    println!("exFAT contiguous 4 MiB in 64 KiB read_at calls: {contiguous:?}");

    let _ = store.into_device();
    let _ = fs::remove_dir_all(&dir);
}
