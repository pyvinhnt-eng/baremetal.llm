# Phase 20 20D: unified memory accounting

## Ledger

`telemetry::memory` (no_std, no alloc) is the shared ledger: `MemCategory` has
12 frozen categories (`Weights`, `RepackedWeights`, `Tokenizer`, `Metadata`,
`KvCache`, `RecurrentState`, `ConvHistory`, `Scratch`, `WorkerLocal`,
`BackendBuffers`, `StorageCache`, `Temporary`) and `MemoryLedger` tracks live
bytes per category, peak live bytes, heap facts (`heap_free`,
`largest_free_block`, `lost_bytes`), an optional budget and admission
refusals. `MemoryBreakdown` carries the ledger as `Option<MemoryLedger>`.

`inference-core::memory` fills the telemetry-independent `[u64; 12]` array in
the same category order:

* weights are classified once from each matrix's `GgmlType` (`Q4_0x4` ->
  `RepackedWeights`, every other matrix type -> `Weights`; norm vectors remain
  in `Weights`) for both Llama and Qwen3.5;
* session state is exact: Llama reports `KvCache` and `Scratch`, Qwen3.5
  reports attention `KvCache`, `RecurrentState`, `ConvHistory` and `Scratch`
  separately;
* `Tokenizer::heap_bytes` reports an estimate of the tokenizer's owned heap
  (exact `Vec`/`String` capacities plus a `BTreeMap` node-layout estimate).

No category is estimated except the documented tokenizer heap estimate; every
other value is an exact owned-buffer byte count.

## Hosted reference

Commands run on the host (Apple arm64, DotProd repack active):

```sh
cargo run -q -p platform-hosted --bin bmllm -- run \
  --model models/smollm2-135m-instruct-q4_0.gguf --prompt "hi" -n 1 --print-token-ids
```

Output memory lines:

```
repack: 211 tensors, 75644928 bytes, 2298 ms
memory: kv_cache=188743680 B scratch=884736 B session_total=189628416 B weights=75785472 B
memory_ledger: weights=140544 B repacked-weights=75644928 B tokenizer=3002955 B kv-cache=188743680 B scratch=884736 B live=268416843 B peak=268416843 B
```

```sh
cargo run -q -p platform-hosted --bin bmllm -- run \
  --model models/qwen3.5-0.8b-q4_0.gguf --prompt "hi" -n 1 --print-token-ids
```

Output memory lines:

```
repack: 159 tensors, 434442240 bytes, 17061 ms
memory: kv_cache=120864768 B scratch=3411200 B session_total=124275968 B weights=424934656 B
memory_ledger: weights=1993984 B repacked-weights=422940672 B tokenizer=17145630 B kv-cache=100663296 B recurrent-state=18874368 B conv-history=1327104 B scratch=3411200 B live=566356254 B peak=566356254 B
```

Both ledgers sum to the existing memory line (`weights`, `kv_cache` =
`kv-cache + recurrent-state + conv-history`, `scratch`) plus `tokenizer`.

## Bare-metal heap facts and kernel output

`platform/qemu-virt/src/heap.rs` (`HeapStats`, additive stats only) reports the
largest contiguous free extent (`largest_free_block`: largest main free-table
entry, small-class bump tail, or one free chunk of a non-empty small class) and
the total free-block count (`free_blocks`: main free-table entries,
small-class bump tails and free-list chunks). Allocation behaviour is
unchanged; `lost_bytes` remains reported.

`kernel/src/infer.rs` prints one `memory_ledger:` line after the run with the
same category/live/peak format, plus `heap_free`, `largest_free_block`,
`free_blocks`, `lost_bytes`, and fragmentation
(`1 - largest_free_block / heap_free`, one-decimal percentage when
`heap_free > 0`).

Command (EMULATED, QEMU `virt`, embedded `stories15M-q4_0.gguf`, 64 greedy
tokens; `tools/qemu-infer.sh` ran both `-smp 4` and `-smp 1` and reported
`qemu-infer: PASS (smp4 == smp1 == llama.cpp reference vectors, 64 tokens)`):

```sh
tools/qemu-infer.sh
```

Line from `target/qemu-infer-smp4.log` (`target/qemu-infer-smp1.log` is
identical):

```
memory_ledger: weights=18350208 B tokenizer=1274355 B kv-cache=1769472 B scratch=465536 B live=21859571 B peak=21859571 B heap_free=2119645120 B largest_free_block=2012217344 B free_blocks=35 lost_bytes=0 B fragmentation=5.1%
```

## Admission control (TUI model select)

`kernel/src/tui_mode.rs` `KernelModelHost::select` now runs a contiguous
allocation admission gate after the existing header-only estimator gate and
before any shard buffer is allocated:

* the ledger budget is the existing `MemoryBudget::usable()`
  (`available - TUI_INFERENCE_RESERVE`, from `memory_budget()`);
* `largest_free_block` comes from `crate::board::heap::stats()` (and the
  refusal message also reports total free only to state that it is not proof
  of a contiguous range);
* the sizes fed to admission are the actual per-shard allocations: each shard
  file's `store.size()` plus model-store's 32-byte alignment slack
  (`ALIGN - 1`), one entry per shard (1 for a single-file model). A split
  model gets one `admit(size)` per shard, and admitted shards consume budget
  headroom for later shards.
* on refusal, `select` returns `ModelErrorKind::OutOfBudget` with a message
  naming the shard number, shard allocation size and largest free block, logs
  `BMLLM: TUI MODEL admission refused shard=... size=...
  largest_free_block=... budget_headroom=... refusals=...` on the serial line,
  and increments `KernelModelHost::admission_refusals` (reported in the
  `MODEL_SWITCH_TEST summary` line).

The pure decision helper `telemetry::memory::admit_contiguous(sizes, budget,
largest_free_block) -> ContiguousAdmission` is host-testable and unit-tested
in `crates/telemetry/src/memory.rs` (`cargo test -p telemetry`). Embedded
models are static slices and allocate no shard buffer, so they remain governed
by the header-only estimator gate.

KV/scratch check (read from `crates/inference-core/src/{lib,qwen35}.rs`):
the Llama KV cache is one contiguous `Vec<f32>` (`kv`), and Qwen3.5 allocates
`kv`, `rec_state` and `conv_state` as three contiguous `Vec<f32>`s; however
their exact per-buffer sizes are computed from model geometry only inside
`Session::new`, and scratch is always 13 (Llama) / 18 (Qwen3.5) separate
`Vec` allocations, not one contiguous allocation. Therefore `select` admits
only the shard buffers as contiguous allocations; KV/scratch remain covered
by the existing header-only estimator gate and the session `max_bytes` check.

## Tests run

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p telemetry
# 35 passed; includes contiguous_admission_checks_each_shard_against_largest_free_block,
# contiguous_admission_accounts_for_prior_shards_in_budget_headroom,
# contiguous_admission_without_observations_admits_everything
cargo test --manifest-path platform/qemu-virt/Cargo.toml --lib heap::tests
# 5 passed; includes largest_free_block_tracks_free_table_and_bump_regions
tools/ci/nostd.sh kernel-clippy
tools/ci/nostd.sh qemu-virt-clippy
```

The host test covers largest-free-block tracking across free-table holes,
allocation shrinking, coalescing, and small-class bump tails.

### TUI model select and model-switch lifecycle (EMULATED)

```sh
tools/qemu-tui-persist.sh
# qemu-tui-persist: PASS
# boot1 BMLLM: TUI RESTORE storage=present model=embedded-model.gguf model_restored=false conversation_id=none turns=0 conversations=0 theme=Phosphor Green
# boot2 BMLLM: TUI RESTORE storage=present model=models/smollm2.gguf model_restored=true conversation_id=1 turns=2 conversations=1 theme=Phosphor Green
# BMLLM: TUI MODEL boot id=models/smollm2.gguf name=smollm2.gguf source=disk quant=F32,Q4_0 sha256=49c84fe2890d8ddeefd3ad21d1034eb1dfc0a1da533a48f0218ad0818c198bd1 via=restored

tools/qemu-disk-lifecycle.sh
# qemu-disk-lifecycle: PASS (4 load/drop cycles returned heap live bytes exactly to baseline; free-list drift bounded in kernel selftest)
# BMLLM: TUI MODEL_SWITCH_TEST summary iterations=4 entries=1 admission_refusals=0 free_baseline=2142550272 free_final=2142550272 free_delta=0 live_baseline=3370 live_final=3370 heap_lost=0 ok=true

BMLLM_LIFECYCLE_MODEL=models/smollm2-135m-instruct-q4_0.gguf \
  BMLLM_LIFECYCLE_DISK_MIB=160 BMLLM_LIFECYCLE_ITERATIONS=3 tools/qemu-disk-lifecycle.sh
# qemu-disk-lifecycle: PASS (3 load/drop cycles returned heap live bytes exactly to baseline; free-list drift bounded in kernel selftest)
# BMLLM: TUI MODEL_SWITCH_TEST summary iterations=3 entries=1 admission_refusals=0 free_baseline=2142550256 free_final=2142550256 free_delta=0 live_baseline=3377 live_final=3377 heap_lost=0 ok=true

BMLLM_LIFECYCLE_MODEL=models/qwen3.5-0.8b-q4_0.gguf \
  BMLLM_LIFECYCLE_DISK_MIB=600 BMLLM_LIFECYCLE_ITERATIONS=2 BMLLM_QEMU_TIMEOUT=1200 \
  tools/qemu-disk-lifecycle.sh
# qemu-disk-lifecycle: PASS (2 load/drop cycles returned heap live bytes exactly to baseline; free-list drift bounded in kernel selftest)
# BMLLM: TUI MODEL_SWITCH_TEST summary iterations=2 entries=1 admission_refusals=0 free_baseline=2142550288 free_final=2142550176 free_delta=-112 live_baseline=3362 live_final=3362 heap_lost=0 ok=true
```

Built with `tools/ci/nostd.sh kernel-build` before the QEMU runs; all three
lifecycle invocations record `admission_refusals=0`.
