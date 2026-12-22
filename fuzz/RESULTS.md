# Phase 23F step 1: fuzz results

Tooling: `cargo-fuzz 0.13.2`, `rustc 1.102.0-nightly (0d885462f 2026-12-07)`,
host `arm64` macOS 26.6.2. Fuzz targets are in `fuzz/fuzz_targets/` and the
`fuzz` crate has its own `[workspace]` and is excluded from the root workspace.

Build: `cd fuzz && cargo +nightly fuzz build` (succeeded).

Each target was run with:

```sh
cargo +nightly fuzz run <target> -- -max_total_time=300 -rss_limit_mb=2048
```

The five targets ran concurrently (one process each, 10-core host). Numbers are
from libFuzzer's final stats line. No target crashed, timed out, or hit the RSS
limit; `fuzz/artifacts/` and `fuzz/regressions/` are empty.

| Target | Wall time | Executions | Final coverage | Result |
|---|---:|---:|---|---|
| `gguf_parse` | 301 s | 12,085,876 | cov 627, ft 1308, corp 367 | no crash |
| `fat32_mount` | 301 s | 382,999 | cov 261, ft 395, corp 30 | no crash |
| `exfat_mount` | 301 s | 2,217,492 | cov 439, ft 851, corp 145 | no crash |
| `gpt_parse` | 301 s | 3,066,933 | cov 187, ft 396, corp 33 | no crash |
| `tokenizer_encode` | 301 s | 607,050 | cov 993, ft 3601, corp 649 | no crash |

## Target notes

- `gguf_parse`: `model_format::Gguf::parse` with small limits (64 tensors, 128
  metadata keys, 4 KiB strings/arrays, 4 dims), then `LlamaConfig::from_gguf`,
  `ModelArch::detect`, `split_info`, and `inference_core::Model::load`.
- `fat32_mount`: `fs_fat32::Fat32::mount` over `MemBlockDevice` (512-byte
  blocks). A valid FAT32 volume requires at least 65,525 clusters, so the target
  pads each input to a 34 MiB in-memory volume (input fills the prefix, the rest
  is zero) and exercises `list`, `size`, `read_at`, and `info`.
- `exfat_mount`: `fs_exfat::ExFat::mount` over a read-only `MemBlockDevice`
  padded to 8 MiB, then `list`, `size`, `read_at`, and `info`.
- `gpt_parse`: `gpt::Gpt::open_checked`, entry decoding, `find_by_name`, and
  `open_with(..., false)` + `validate_entries` over `MemBlockDevice`.
- `tokenizer_encode`: builds a small SPM tokenizer GGUF fixture in code, loads
  it once with `Tokenizer::from_gguf`, encodes arbitrary input bytes as
  UTF-8-lossy text with a bounded token limit, and exercises `piece_bytes`,
  `decode`, `kind`, and `token_id`.

Seed corpora used for the runs (kept in the git-ignored `fuzz/corpus/`) were a
small valid llama GGUF, a valid GPT image, and 1 MiB prefixes of FAT32/exFAT
images generated with `tools/mkdisk`. Empty starting corpora would not reach a
mountable filesystem geometry within the default libFuzzer input length cap.

## Miri

Tooling: Miri was already installed on the nightly toolchain
(`miri-aarch64-apple-darwin` component; `cargo +nightly miri --version` reports
`miri 0.1.0 (0d885462f4 2026-12-07)`), with `rustc 1.102.0-nightly (0d885462f
2026-12-07)`. `cargo +nightly miri setup` reported an existing sysroot. Runs
used default Miri isolation unless noted; wall times are from the shell `time`
builtin including compilation.

| Crate | Command | Result | Wall time | Skips |
|---|---|---|---:|---|
| `model-format` | `cargo +nightly miri test -p model-format -- --skip qwen35_real_file_config` | 34 passed, 0 failed; no UB | 28.6 s | 1: `qwen35_real_file_config` (reads `models/qwen3.5-0.8b-q4_0.gguf`; aborts under isolation with `open` not available) |
| `tokenizer` | `cargo +nightly miri test -p tokenizer -- --skip llama_tokenize_parity --skip qwen35_tokenizer_parity` | 20 passed (19 lib + 1 alloc_bounds), 0 failed; no UB | 30.2 s | 2: `llama_tokenize_parity`, `qwen35_tokenizer_parity` (read model/vector files; abort under isolation with `stat` not available) |
| `fs-fat32` | `cargo +nightly miri test -p fs-fat32 --lib -- --skip random_corruption_never_panics_and_reports_errors --skip torn_replace_after_every_block_boundary --skip torn_create_across_directory_extension_and_every_block_boundary` | 12 passed, 0 failed; no UB | 150.8 s | 3 unit tests skipped as >10 min each under Miri (boundary/mutation loops) |
| `fs-fat32` | `cargo +nightly miri test -p fs-fat32 --test malformed_fat32` | 8 passed, 0 failed; no UB | 9.5 s | — |
| `fs-exfat` | `cargo +nightly miri test -p fs-exfat --lib -- --test-threads=1 --skip mutation_fuzz_never_panics` | 25 passed, 0 failed; no UB | 266.7 s | 1 unit test: `mutation_fuzz_never_panics` (>4 min, stopped at 240 s cap); plus integration tests not run |
| `fs-exfat` | `cargo +nightly miri test -p fs-exfat --test malformed_exfat` | 8 passed, 0 failed; no UB | 57.0 s | — |
| `gpt` | `cargo +nightly miri test -p gpt --lib` | 24 passed, 0 failed; no UB | 45.7 s | — |
| `gpt` | `cargo +nightly miri test -p gpt --test malformed_gpt` | 6 passed, 0 failed; no UB | 41.4 s | — |
| `fs-mount` | `cargo +nightly miri test -p fs-mount --lib -- --skip mounts_fat32_image_and_reads_files --skip mounts_exfat_image_and_reports_read_only_writes` | 4 passed, 0 failed; no UB | 0.73 s | 2 unit tests (build images via `mkdisk` in a host temp dir; abort under isolation with `lstat` not available) and 2 tests in `tests/refresh.rs` (host temp files, not run) |
| `backend-scalar` | `cargo +nightly miri test -p backend-scalar` | 2 passed, 1 failed; no UB | 0.70 s | no skips; see note below |
| `inference-core` | `cargo +nightly miri test -p inference-core --lib -- --skip real_model --skip plan_bytes_for_f32_f16_q8_0 --skip llama_session_plan_matches_memory --skip qwen35_session_plan_matches_memory` | PARTIAL: 16 passed, then aborted on an isolation `stat` error; no UB | 29.7 s | 7 filtered by the skip flags, 1 `#[ignore]`d measurement; rest not reached |
| `inference-core` | `cargo +nightly miri test -p inference-core --lib atomic_view_tests` | 1 passed (`as_atomic_bits_stores_into_the_slice`); no UB | 1.5 s | — |

Notes:

- `inference-core`: the run did not reach a 900 s timeout; it exited by itself
  after 29.7 s when `memory::tests::llama_ledger_categories_and_totals` probed
  for real model files and hit `stat` not available under Miri isolation. A
  first attempt without the plan skips exited after 28.2 s at
  `kv_tests::plan_bytes_for_f32_f16_q8_0` for the same reason. The `unsafe`
  atomic slice view in `inference-core` (`as_atomic_bits`) was exercised by
  the passing `atomic_view_tests` test; the remaining lib tests and the
  `crates/inference-core/tests/` integration tests were not run.
- `backend-scalar`: `tests::math_helpers` failed its own comparison at
  `exp(-78.6)` (`backends/scalar/src/lib.rs:741`), a floating-point accuracy
  difference between Miri's `f32::exp` and the scalar `expf` approximation
  under the test's `3e-7` relative tolerance. Miri reported no UB diagnostic;
  this is a test-tolerance failure, not a memory-safety finding.
- Integration tests in `fs-fat32` (`cache_invalidation.rs`,
  `host_baseline.rs`) and `fs-exfat` (`cache_invalidation.rs`,
  `host_baseline.rs`) were not run: they use host temp directories, `mkdisk`,
  `gguf-inspect` and real model fixtures under Miri isolation.
- `backend-aarch64`: NOT COVERED. It contains inline assembly, which Miri
  cannot execute.
- No undefined behaviour was reported in any crate; no F23-SEC-n items were
  opened.
