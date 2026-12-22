//! Oversized input must fail fast with `TooManyTokens` and bounded allocation.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use model_format::{Gguf, Limits};
use tokenizer::{Tokenizer, TokenizerError};

#[derive(Debug)]
struct Counting;

static TRACK: AtomicBool = AtomicBool::new(false);
static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

// SAFETY: delegates every allocation to the system allocator unchanged,
// only adding an atomic byte counter while TRACK is enabled.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarding the same layout to System.
        let p = unsafe { System.alloc(layout) };
        if TRACK.load(Ordering::SeqCst) && !p.is_null() {
            ALLOCATED.fetch_add(layout.size(), Ordering::SeqCst);
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarding the same layout to System.
        let p = unsafe { System.alloc_zeroed(layout) };
        if TRACK.load(Ordering::SeqCst) && !p.is_null() {
            ALLOCATED.fetch_add(layout.size(), Ordering::SeqCst);
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: ptr/layout came from the system allocator.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: forwarding the validated realloc request to System.
        let p = unsafe { System.realloc(ptr, layout, new_size) };
        if TRACK.load(Ordering::SeqCst) && !p.is_null() {
            ALLOCATED.fetch_add(new_size, Ordering::SeqCst);
        }
        p
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
fn kv_str(out: &mut Vec<u8>, key: &str, val: &str) {
    push_str(out, key);
    out.extend_from_slice(&8u32.to_le_bytes());
    push_str(out, val);
}
fn kv_bool(out: &mut Vec<u8>, key: &str, val: bool) {
    push_str(out, key);
    out.extend_from_slice(&7u32.to_le_bytes());
    out.push(u8::from(val));
}
fn kv_u32(out: &mut Vec<u8>, key: &str, val: u32) {
    push_str(out, key);
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&val.to_le_bytes());
}
fn kv_str_array(out: &mut Vec<u8>, key: &str, vals: &[&str]) {
    push_str(out, key);
    out.extend_from_slice(&9u32.to_le_bytes());
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
    for v in vals {
        push_str(out, v);
    }
}
fn kv_i32_array(out: &mut Vec<u8>, key: &str, vals: &[i32]) {
    push_str(out, key);
    out.extend_from_slice(&9u32.to_le_bytes());
    out.extend_from_slice(&5u32.to_le_bytes());
    out.extend_from_slice(&(vals.len() as u64).to_le_bytes());
    for &v in vals {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

fn qwen35_tokenizer() -> Tokenizer {
    let toks = [
        "<unk>",
        "H",
        "e",
        "l",
        "o",
        "He",
        "Hel",
        "Hell",
        "Hello",
        "!",
        "1",
        "2",
        "3",
        "\u{120}",
        "\u{120}w",
        "\u{120}wo",
        "\u{120}wor",
        "\u{120}worl",
        "\u{120}world",
        "world",
        ",",
    ];
    let kinds = [
        2i32, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    ];
    let merges = [
        "H e",
        "He l",
        "Hel l",
        "Hell o",
        "\u{120} w",
        "\u{120}w o",
        "\u{120}wo r",
        "\u{120}wor l",
        "\u{120}worl d",
        "w o",
        "wo r",
        "wor l",
        "worl d",
    ];
    let mut kv = Vec::new();
    kv_str(&mut kv, "tokenizer.ggml.model", "gpt2");
    kv_str(&mut kv, "tokenizer.ggml.pre", "qwen35");
    kv_str_array(&mut kv, "tokenizer.ggml.tokens", &toks);
    kv_i32_array(&mut kv, "tokenizer.ggml.token_type", &kinds);
    kv_str_array(&mut kv, "tokenizer.ggml.merges", &merges);
    kv_u32(&mut kv, "tokenizer.ggml.bos_token_id", 0);
    kv_u32(&mut kv, "tokenizer.ggml.eos_token_id", 0);
    kv_u32(&mut kv, "tokenizer.ggml.unknown_token_id", 0);
    kv_bool(&mut kv, "tokenizer.ggml.add_bos_token", false);
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&8u64.to_le_bytes());
    out.extend_from_slice(&kv);
    let g = Gguf::parse(&out, &Limits::default()).unwrap();
    Tokenizer::from_gguf(&g).unwrap()
}

#[test]
fn oversized_input_fails_fast_with_bounded_allocation() {
    let tok = qwen35_tokenizer();
    // 8 MiB of text; a single token covers at most `max_token_len` bytes, so
    // 16 tokens cannot possibly cover this input.
    let huge = "a,".repeat(4 * 1024 * 1024);
    let mut out = Vec::new();
    ALLOCATED.store(0, Ordering::SeqCst);
    TRACK.store(true, Ordering::SeqCst);
    let start = Instant::now();
    let result = tok.encode(&huge, false, 16, &mut out);
    let elapsed = start.elapsed();
    TRACK.store(false, Ordering::SeqCst);
    let allocated = ALLOCATED.load(Ordering::SeqCst);
    assert_eq!(result, Err(TokenizerError::TooManyTokens));
    assert!(elapsed < Duration::from_secs(1), "encode took {elapsed:?}");
    // The byte-length bound rejects before allocating anything proportional
    // to the 8 MiB input (a char buffer alone would be 32 MiB).
    assert!(allocated < 64 * 1024, "allocated {allocated} bytes");
    assert!(out.is_empty());
}
