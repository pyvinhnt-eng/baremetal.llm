# Phase 20 D2: recurrent-state checkpointing and bounded cancel recovery

Workstream R, step 1 (design and measurements only). No production behaviour
changed in this step; the only code added is the ignored measurement test in
`crates/inference-core/src/conversation.rs`.

Status: DESIGN APPROVED; steps 2 (inference-core) and 3 (frontend wiring)
implemented, see section 7. Default behaviour changed only after contract 9
was reviewed.

## 1. What Qwen3.5 state can and cannot be rewritten

`Qwen35State` holds three per-session buffers (`crates/inference-core/src/qwen35.rs`):

* attention KV cache — position-indexed (`kv`); slots `0..pos` are read,
  slots `>= pos` are stale and overwritten by the next prefill/decode;
* DeltaNet recurrent state (`rec_state`) — updated token by token, not
  position-indexed, cannot be truncated;
* causal-convolution history (`conv_state`) — updated token by token, not
  position-indexed, cannot be truncated.

`Session::truncate` currently returns `false` for Qwen3.5, so `Conversation::rollback`
cannot rewind at all. On cancellation `Session::forward_qwen35` resets the
whole session (`pos = 0`, recurrent and conv state zeroed). `Conversation::rollback`
then resets the conversation: under `ThinkingHistory::TemplateCompatible` with a
complete template history it keeps `template_history` and replays it at the next
turn; otherwise it sets `history_dropped` and the frontends report a full reset
(TUI `take_history_reset`, kernel `CHAT conversation reset`, Android
`history_reset`).

A checkpoint therefore only needs to copy `rec_state` and `conv_state`. The
attention KV cache does **not** need copying: an uncommitted turn only writes
slots at positions `>= boundary`, so slots `0..boundary` still hold the
committed tokens, and restoring `pos = boundary` makes the slots at and beyond
`boundary` unreachable until they are overwritten.

## 2. Measurements (HOST TESTED)

Host: macOS/arm64 (Darwin arm64), Apple M5, Rust 1.94.1 / Cargo 1.94.1.
Model: `models/qwen3.5-0.8b-q4_0.gguf`, repacked Q4_0x4
(`repack_ms=107 weight_bytes=424934656`). Backend: `aarch64` with
`neon/fp16/dotprod`, `InlinePool`. Test: `#[ignore]`d
`conversation::measurement::measure_recurrent_checkpoint_cost` in
`crates/inference-core/src/conversation.rs`.

Exact command:

```sh
cargo test -p inference-core --release --lib measure_recurrent_checkpoint_cost \
  -- --ignored --nocapture
```

Raw output:

```text
host=macOS/arm64 backend=aarch64 model=qwen3.5-0.8b-q4_0.gguf repacked=true repack_ms=107 weight_bytes=424934656
ctx=512 kv_cache=12582912 recurrent=18874368 conv=1327104 recurrent_plus_conv=20201472 scratch=3396864 kv_cache_bytes=32784384 scratch_bytes=3396864
memcpy ctx=512 bytes=20201472 mean_ns=419330 (iters=200, 48.2 GB/s)
ctx=2048 kv_cache=50331648 recurrent=18874368 conv=1327104 recurrent_plus_conv=20201472 scratch=3403008 kv_cache_bytes=70533120 scratch_bytes=3403008
memcpy ctx=2048 bytes=20201472 mean_ns=369014 (iters=200, 54.7 GB/s)
decode ctx=512 samples=32 mean_ms=9.35 median_ms=9.24 min_ms=8.92 max_ms=9.96 tok_s=108.22
prefill64 ctx=512 runs=3 mean_ms=303.2 median_ms=302.8 tok_s=211.4 all_ms=[311.870083, 302.76187500000003, 294.967125]
```

How the numbers were obtained:

* State bytes come from `inference_core::memory::fill_session_memory` (the
  ledger classifier) on a freshly allocated session at each context length.
  `recurrent_plus_conv` is `RECURRENT_STATE + CONV_HISTORY`.
* `memcpy` is `dst.copy_from_slice(&src)` over a heap buffer of exactly
  `recurrent_plus_conv` bytes, 10 warmups + 200 timed iterations, mean
  nanoseconds per copy (`std::hint::black_box` around source and destination).
* `decode` times 32 consecutive `Session::decode` calls (after prefilling and
  warming up 4 tokens), one token per sample, on a context-512 session.
* `prefill64` times `Session::prefill` of 64 tokens on three fresh
  context-512 sessions (after the decode run had warmed the weights and code).

Summary:

| Quantity | Value |
|---|---|
| Recurrent state (`rec_state`) | 18,874,368 B (18.0 MiB) |
| Conv history (`conv_state`) | 1,327,104 B (1.27 MiB) |
| **Recurrent + conv checkpoint** | **20,201,472 B (19.27 MiB)** |
| Attention KV, context 512 | 12,582,912 B (included in `kv_cache=32,784,384 B` with rec+conv) |
| Attention KV, context 2048 | 50,331,648 B (included in `kv_cache=70,533,120 B` with rec+conv) |
| One checkpoint memcpy, context 512 | 419,330 ns mean (48.2 GB/s) |
| One checkpoint memcpy, context 2048 | 369,014 ns mean (54.7 GB/s) |
| One decode token (context 512) | 9.24 ms median, 9.35 ms mean, 108.22 tok/s |
| One 64-token prefill chunk (context 512) | 302.8 ms median, 303.2 ms mean, 211.4 tok/s |

The recurrent + conv size is independent of `context_len`: the geometry
formula in `Qwen35State::new` allocates `rec_layers * v_heads * state_size^2`
recurrent floats and `rec_layers * conv_channels * (conv_kernel - 1)` conv
floats; only the attention KV and the attention score scratch scale with
`context_len`. Both context lengths therefore report the same 20,201,472 B.

Derived cost (arithmetic from the measured values, not separately timed):
one copy is about 4.0-4.5% of one decode token (0.369-0.419 ms vs 9.24 ms
median) and about 0.12-0.14% of one 64-token prefill chunk (0.369-0.419 ms vs
302.8 ms median). A copy per generated token would therefore add about 4% to
decode with no benefit (Conversation never rolls back inside a committed
turn); a copy at each committed turn boundary is one copy per turn.

## 3. Options considered

All costs below use the measured 20,201,472 B snapshot, 0.37-0.42 ms per
snapshot copy, 9.24 ms per decoded token, and 302.8 ms per 64-token prefill
chunk on the measurement host.

1. **Turn-boundary checkpoint (recommended).** One snapshot of recurrent +
   conv state taken at each committed turn boundary; restore it on any
   rollback of the following uncommitted turn.
   * Memory: exactly one snapshot, 20,201,472 B for Qwen3.5 0.8B (0 B for
     rewindable Llama models, which keep `truncate`).
   * Time: one 0.37-0.42 ms copy on each successful commit
     (`finish_turn`, `cancel` with a committed partial turn) and one on each
     rollback; zero cost per prefilled chunk or generated token.
   * Recovery: exact state at the last committed boundary; committed history
     kept for prefill cancellation/error/exhaustion, decode cancellation
     rollback, thermal stops, and commit-tail failures. No token is re-prefilled
     and no replay latency is paid.
2. **Chunk-boundary checkpoints.** Snapshot after every prefill chunk (BATCH
   tokens) and/or every decoded token.
   * Memory: either a history/ring of snapshots at `k * 20,201,472 B` or one
     snapshot overwritten at each chunk, which cannot express "last committed
     turn" because the turn is not committed yet.
   * Time: 0.37-0.42 ms copy per prefill chunk (still small, 0.12-0.14% of a
     64-token chunk) and 4.0-4.5% of every decode token if per token; a ring
     multiplies the 19.27 MiB by its depth.
   * Recovery: no better than turn-boundary for Conversation's semantics — a
     cancelled/failed turn is discarded as a whole (or committed with visible
     tokens on decode cancel); Conversation never asks to rewind to an
     intermediate token of an uncommitted turn. It only adds memory and
     per-token cost, which contract 9 explicitly says to avoid unless measured
     and documented.
3. **Committed-turn replay.** Keep the committed token list; on rollback reset
   the session and prefill the committed tokens again (the existing
   `TemplateCompatible` mechanism, extended to the generated history).
   * Memory: 0 extra state bytes, but requires a full committed token history
     (frontends such as the kernel chat loop and Android engine do not
     currently retain one) plus the 20,201,472 B state is still live.
   * Time: rollback costs a full prefill of the committed history. At the
     measured 302.8 ms per 64-token chunk, scaling the measured chunk linearly
     gives 8 * 302.8 ms = 2.42 s for 512 committed tokens of pause on a
     cancel (attention cost makes it no smaller), versus 0.37-0.42 ms for a
     restore; the gap grows with history length.
   * Also changes model numerics only if replay is bit-identical; it is the
     slowest option on cancel, though it needs no state copy.
4. **Selective snapshots.** Snapshot only some layers (no: DeltaNet layers
   feed later layers, so a partial layer snapshot cannot restore a consistent
   hidden state), or only at selected risky boundaries (context pressure,
   before commit), or with a bounded pool of N slots.
   * Selective-in-time (e.g. only before a risky commit tail) saves at most
     one 0.37-0.42 ms copy per turn but complicates admission and misses
     ordinary prefill cancels and thermal stops.
   * A multi-slot pool costs `N * 20,201,472 B`; Conversation only ever needs
     its current committed boundary, so the extra slots have no consumer.
   * Quantising/compressing the snapshot would be lossy and break
     token-identity; rejected.
5. **Reconstruction.** Recompute recurrent + conv state from committed token
   history (a forward pass over the history, or an inverse DeltaNet update).
   * Time: recomputation is a prefill of the history (same cost class as
     option 3, at least ~302.8 ms per 64 committed tokens), and inverse
     updates are not exact in f32 and would drift.
   * Memory: needs the token history and temporary scratch; no advantage over
     a single 19.27 MiB snapshot at rollback time, and it still cannot recover
     without the committed tokens. Rejected.

**Recommendation: option 1 — a single turn-boundary checkpoint of
recurrent + conv state (two buffers, admitted via the ledger), refreshed on
every successful commit and restored on every rollback.** It is exact, adds
0.37-0.42 ms per committed turn (zero per token and per chunk), bounds memory
at one 20,201,472 B snapshot for Qwen3.5 0.8B independent of context length,
and preserves committed history across cancel, thermal stop, and context
exhaustion.

## 4. Recommended API and mechanics

### 4.1 `crates/inference-core/src/checkpoint.rs` (new)

* `CheckpointPlan { recurrent_bytes: u64, conv_bytes: u64 }` returned by
  `checkpoint::plan(model) -> CheckpointPlan` with `total_bytes()` and
  `is_needed()`. It computes the exact sizes from the Qwen3.5 geometry
  (`rec_layers * v_heads * state_size^2 * 4` and
  `rec_layers * conv_channels * (conv_kernel - 1) * 4`); for Llama it is
  `{0, 0}`. No allocation. Frontends can pass the two byte counts to
  `telemetry::memory::admit_contiguous(&[recurrent_bytes, conv_bytes],
  budget, largest_free_block)` before enabling it, matching contract 5.
* `RecurrentCheckpoint { rec: Vec<f32>, conv: Vec<f32>, boundary: usize }`
  holding the single snapshot. `try_alloc(plan, budget, largest_free_block)`
  refuses when the bytes exceed budget headroom or the largest contiguous
  free block (same rule as `MemoryLedger::admit`) and returns
  `CheckpointAdmission::{Admitted { .. }, Refused { .. }, NotNeeded }`;
  allocation failure also yields `Refused`/`NotNeeded`, never a panic.
  `capture(&mut self, session)` copies the current recurrent + conv slices
  from `Qwen35State` and records `session.position()` as its boundary;
  `restore(&self, session) -> bool` copies them back, sets
  `session.pos = self.boundary`, and returns `true` only when the session is
  Qwen3.5 and the snapshot is valid at that boundary.
* No new dependency: `checkpoint.rs` stays `no_std + alloc`, no `unsafe`, and
  does not depend on `telemetry` (frontends own `admit_contiguous`).

### 4.2 `crates/inference-core/src/qwen35.rs` (recurrent + conv parts)

Add `pub(crate)` methods on `Qwen35State`:
`snapshot_recurrent(&self, rec_out: &mut [f32], conv_out: &mut [f32])` and
`restore_recurrent(&mut self, rec: &[f32], conv: &[f32]) -> bool` (length
checked). `reset` stays as is. No change to `forward_batch`, numerics, or
allocation geometry.

### 4.3 `crates/inference-core/src/lib.rs` (additive seam — owner K)

`Session` fields are private to `lib.rs`, so step 2 needs a small additive
seam there (coordinate with the owner of `lib.rs`; this workstream does not
edit `lib.rs`):
`pub(crate) fn snapshot_recurrent_state(&self, ..)` /
`pub(crate) fn restore_recurrent_state(&mut self, pos: usize, ..) -> bool`
wrapping `Qwen35State` and setting `pos`, plus maybe
`pub(crate) fn has_recurrent_state(&self) -> bool`. `Session::prefill`/`decode`
keep their public cancellation contract unchanged (a direct `Session` user
still gets a reset session on cancel); `Conversation` restores its checkpoint
after an `Err(Cancelled)`/error, which also repairs the `pos = 0` reset done
by `forward_qwen35`. On the rare cancel path this does the existing reset
zeroing plus one measured 0.37-0.42 ms 20.2 MB restore copy; it is not on the
token hot path.

### 4.4 `Conversation` (`crates/inference-core/src/conversation.rs`)

* Keep `Conversation::new` / `with_template` signatures; add
  `enable_checkpoint(&mut self, budget: Option<u64>, largest_free_block: Option<u64>) -> CheckpointAdmission`.
  When enabled, capture the state at the current `session.position()` as the
  initial boundary (covers a fresh session at 0 and a session prefilled by a
  TUI engine reconfigure). Frontends that do not call it keep today's
  reset-on-rollback fallback. Recommended default after review: TUI, kernel
  and Android enable it for Qwen3.5 under their session budget/heap facts.
* **Checkpoint refresh:** after every successful `finish_turn`, after every
  successful `cancel` that returns `CommittedPartial`, and on initial enable.
  `record_template_turn` does not refresh it (the model state is still the
  generated committed turn and the checkpoint remains valid at the same
  boundary).
* **Rollback:** for Qwen3.5, always restore through the checkpoint when it is
  admitted and valid; for Llama keep the existing `truncate` path; if no
  checkpoint is available, keep the existing reset path (with
  `history_dropped`/TemplateCompatible retention) unchanged. After restore
  clear `queued`, `queued_pos`, `last_sampled = None`, `logits_valid = false`,
  `assistant_sampled = 0`, `turn_close`, and leave `boundary` unchanged.
  `pos = boundary` plus stale-slot overwrite means the discarded turn's tokens
  are never read again and the next token is applied exactly once at
  `boundary`.
* **Reporting:** add
  `pub enum RecoveryOutcome { Recovered, Reset }` and
  `Conversation::take_recovery_outcome(&mut self) -> Option<RecoveryOutcome>`
  (and keep `take_history_dropped()` for compatibility). `Recovered` means
  committed history is intact or preserved as replayable template history;
  `Reset` means the conversation was reset and history dropped
  (`history_dropped = true`), with a reason (checkpoint refused/unavailable).
  Set it in every rollback path; explicit `reset()` is a user reset and clears
  the outcome (not a recovery event).

### 4.5 TemplateCompatible replay interaction

* A replay turn starts in `begin_user_turn` by resetting the session,
  `boundary = 0`, `kv_is_template = true`, and queueing `template_history`
  ahead of the new user turn. The checkpoint is re-anchored to boundary 0
  (state is empty, so restore is `session.reset()`; no snapshot copy is
  needed). A rollback during that replay restores pos 0, clears the turn,
  sets `kv_is_template = false` when `template_history` is non-empty (existing
  rule), keeps `template_history`, and reports `Recovered`: the next turn
  replays the complete template history again. No replayed token is applied
  twice because the next replay restarts from position 0.
* `template_incomplete` (restored conversations with no template copy) still
  disables replay; a rollback there reports `Reset` if no checkpoint can
  restore the pre-replay boundary, exactly like today.
* A successful replay turn commits at the new boundary and refreshes the
  checkpoint to the generated state; the template history remains recorded
  for a later policy switch.
* Switching to `TemplateCompatible` only takes effect at the next
  `begin_user_turn`, which re-anchors the checkpoint to boundary 0 as above.

### 4.6 Memory bound and ledger accounting

* **Bound: exactly one checkpoint slot per Conversation.** Conversation only
  rolls back to its current committed boundary, never to an older committed
  turn; older snapshots would be unreachable. No snapshot accumulates with
  turn count.
* Size for Qwen3.5 0.8B: 20,201,472 B (recurrent 18,874,368 B + conv
  1,327,104 B), independent of context length 512/2048 (section 2). Llama:
  0 B (rewindable with `truncate`, no checkpoint allocated).
* Admission: frontends get `checkpoint::plan(model)` (~no allocation) and
  must pass the bytes through `telemetry::memory::admit_contiguous` (budget
  headroom and `largest_free_block`) before `enable_checkpoint`; refusal falls
  back to reset semantics and reports `Reset` on recovery. The session's
  existing `max_bytes` check is not bypassed: `enable_checkpoint` also refuses
  when the snapshot would exceed the session budget.
* Ledger classification: the frozen `MemCategory` list has no Checkpoint
  variant, so report the snapshot bytes under `RecurrentState` and
  `ConvHistory` (they are exact copies of those buffers; sizes in the plan)
  rather than double-counting them under `Temporary`. `fill_session_memory`
  remains the single classifier for live buffers; frontends add the checkpoint
  entry when enabled and include it in `engine_memory_bytes`/live reports.
  This classification is a review question for the orchestrator.
* Admission refusal is non-fatal: the conversation behaves exactly as today
  (reset on non-rewindable rollback, `history_reset`/reset line) and the
  recovery outcome says `Reset`, so the UI never claims history was kept.

## 5. Required recovery outcomes (exact semantics)

All rows assume a Qwen3.5 conversation with an admitted checkpoint; the
fallback when refused is the current reset behaviour and outcome `Reset`
(history dropped, UI notified through `history_reset` / kernel reset line).
Llama models keep `truncate` and report `Recovered` on rollback.

| Path | Trigger | State result | `CancelOutcome` / error | Recovery outcome | History |
|---|---|---|---|---|---|
| Cancel during prefill (no assistant token) | `cancel()` while pending prefill | Restore checkpoint at previous committed boundary; user turn removed; attention slots `>= boundary` stale/unread | `RolledBack` | `Recovered` | Previous committed turns kept in model state; next turn starts at `boundary` with no token applied twice |
| Cancel during prefill of a TemplateCompatible replay | `cancel()` while replay+user turn pending | Restore to boundary 0 (`session.reset`); template history kept, `kv_is_template=false` | `RolledBack` | `Recovered` | `template_history` preserved; next turn replays whole history once from position 0 |
| Cancel during decode, closing tail fits | `cancel()` with `assistant_sampled >= 1` and tail decodes | Visible tokens decoded/kept once, tail appended; `boundary` advances; checkpoint refreshed | `CommittedPartial { assistant_tokens }` | `Recovered` | Visible partial assistant turn committed as new committed boundary; no discarded token kept |
| Cancel during decode, closing tail does not fit / cancels | tail decode returns `ContextExhausted`/`Cancelled` | Restore checkpoint at previous boundary; partial turn removed | `RolledBack` | `Recovered` (previous history kept) | Previous committed turns kept; partial visible turn discarded from state (UI clears on `RolledBack`) |
| Thermal stop during prefill | `StepHook` returns `false` in `prefill_step_with_hook` -> `Cancelled` | `Session::forward_qwen35` reset repaired by checkpoint restore at `boundary` | `InferenceError::Cancelled` | `Recovered` | Uncommitted user turn discarded; previous committed history kept; no partial user token in state |
| Thermal stop during decode | Hook cancels feeding a token or guard stops before/after sampling | Checkpoint restore or `discard_turn` restores `boundary`; uncommitted turn (prompt + partial reply) removed | `InferenceError::Cancelled` / frontend thermal stop | `Recovered` | Previous committed history kept; partial reply never committed and no discarded token retained; user can send a new turn |
| Thermal stop during commit tail | `finish_turn_with_hook` returns `Cancelled` while decoding close/end/suffix | Restore checkpoint at previous boundary | `InferenceError::Cancelled` | `Recovered` | Partial reply discarded; previous committed history kept; not committed past a thermal stop |
| Context exhausted before prefill | queued turn (or replay+user) does not fit remaining context | Rollback restores previous committed boundary (or boundary 0 during replay) | `ContextExhausted` | `Recovered` | Previous committed history kept; user can send a shorter turn (under replay, template history preserved for replay) |
| Context exhausted during decode | `Session::decode` at `pos == context_len` for previous token, or decode step | Restore checkpoint at previous boundary; uncommitted turn removed | `ContextExhausted` | `Recovered` | Previous committed history kept; no token applied twice; turn ended as context-exhausted |
| Any other prefill/decode/finish error | I/O/model/token errors before or during a unit | Checkpoint restore at previous boundary when valid; else fallback reset | `Err(e)` | `Recovered` if restored, `Reset` if fallback | Never commits partial output; history kept when checkpoint restores |
| Explicit `/reset` / UI reset | user reset | `session.reset`, boundary 0, template history cleared, checkpoint state cleared | n/a | explicit reset (not a recovery event) | Conversation intentionally cleared |

Frontend wiring in step 2 (all owned by R per the Wave 3 table, plus the
`lib.rs` seam above):

* TUI `crates/tui/src/engine.rs`: enable the checkpoint when constructing
  `CoreEngine` and when rebuilding the session in `reconfigure` (capture the
  already-prefilled history boundary); expose
  `fn take_recovery_outcome(&mut self) -> Option<RecoveryOutcome>` on the
  `Engine` trait (default `None`), set it on cancel, `abort_turn`/error, and
  context exhaustion, and keep `take_history_reset()` true only for `Reset`.
  `sync_dropped_history` already truncates the UI mirror to `conv.position()`
  and preserves/replaces it for replay.
* `kernel/src/chat_mode.rs`: enable the checkpoint for Qwen3.5; on
  prefill/decode/finish cancellation, context exhaustion, or error call
  `discard_turn`/rely on the conversation's rollback and print an explicit
  recovered-vs-reset line instead of unconditionally resetting the Qwen3.5
  conversation. Only the fallback (`Reset`) path resets and reports history
  dropped; recovered keeps the conversation available for the next prompt.
* `platform/android/src/engine.rs`: enable the checkpoint in
  `create_session` (or first turn) under the session budget; the existing
  `finish_cancel` already maps `RolledBack`/`CommittedPartial`, and
  `generate_locked` already relies on `decode_step` rollback on
  `ContextExhausted`. Add a recovery field (`"recovered"`/`"reset"`) to the
  live/final JSON beside `history_reset`/`cancel_outcome`, and set
  `history_reset` only for `Reset`. A user cancel during prefill reports
  `rolled_back` + `recovered`; a user cancel during decode reports
  `committed_partial` + `recovered`; thermal-style hook cancels and
  context-exhausted turns report `recovered` with the previous committed
  history intact.

## 6. Open questions for review

1. Ownership: step 2 needs the small additive `pub(crate)` checkpoint
   save/restore methods on `Session` in `crates/inference-core/src/lib.rs`,
   owned by workstream K. Approve that coordination (or assign the seam).
2. Ledger category for the checkpoint snapshot: `RecurrentState` +
   `ConvHistory` (recommended, exact copies of those buffers) vs
   `Temporary`. Contract 5 freezes `MemCategory`, so no new variant.
3. Default enablement: recommend enabling for Qwen3.5 in TUI, kernel and
   Android whenever admission succeeds, with automatic fallback to `Reset`
   when refused; confirm this is the reviewed default for contract 9.
4. Android JSON: confirm the field name/shape for `recovered`/`reset`
   (proposed `"recovery":"recovered"|"reset"` next to existing
   `"history_reset"`), and whether kernel should keep the existing
   `conversation reset` wording only on the fallback path.

## 7. Implementation (steps 2-3, HOST TESTED)

Approved decisions: (1) the `Session` snapshot/restore methods live in
`crates/inference-core/src/checkpoint.rs` as an `impl Session` block; the only
`lib.rs` line added is `pub mod checkpoint;`; (2) checkpoint bytes are
classified under `RecurrentState` + `ConvHistory`; (3) the checkpoint is
enabled by default for Qwen3.5 with fallible `try_reserve_exact` allocation
and a reset fallback on refusal; (4) Android JSON field
`"recovery":"recovered"|"reset"|null`.

### 7.1 inference-core (step 2, commit 5403085 plus a step-3 rollback fix)

* `checkpoint.rs`: `CheckpointPlan` / `plan(model)`, `CheckpointAdmission`,
  `RecurrentCheckpoint` (`try_alloc` with budget/largest-free-block checks and
  fallible allocation, `capture`, `anchor_empty`, `restore`,
  `memory_bytes`), and the `impl Session` seams
  (`has_recurrent_state`, `snapshot_recurrent_state`,
  `restore_recurrent_state`). Attention KV is position-addressed, so restore
  copies recurrent + conv and sets `pos = boundary`; slots at/after the
  boundary are overwritten by the next forward pass.
* `qwen35.rs`: length-checked `snapshot_recurrent` / `restore_recurrent` on
  `Qwen35State` (the buffers `delta_net_chunk` mutates).
* `conversation.rs`: one snapshot per Qwen3.5 `Conversation`, enabled by
  default in `Conversation::new`; refreshed on `finish_turn`, a partial
  `cancel` (`CommittedPartial`), and when a `TemplateCompatible` replay
  prefix prefill completes (the replay stops exactly at the committed template
  boundary before user tokens are applied). Rollback restores the checkpoint
  when `truncate` cannot rewind, keeps Llama's `truncate` path unchanged, and
  otherwise keeps the reset fallback. `Conversation::take_recovery()` returns
  `Recovery::Recovered` or `Recovery::Reset`; a rollback with nothing left to
  rewind (e.g. a second `discard_turn` after an error-path rollback) preserves
  an existing `Reset` outcome instead of masking it.
* `memory.rs`: `fill_checkpoint_memory` and `fill_conversation_memory` add
  the snapshot bytes to `RecurrentState` + `ConvHistory`.

Bit-identical recovery tests compare recovered conversations (cancel
mid-prefill, hook cancel mid-decode, partial decode cancel, TemplateCompatible
replay cancel) against fresh conversations built only from the committed
transcript, using both `InlinePool` and a 4-worker threaded pool (including
`delta_net_chunk` head-group parallelism after the `phase20` merge), plus an
ignored real-model release test.

### 7.2 TUI engine (`crates/tui/src/engine.rs`)

`CoreEngine::sync_dropped_history` now consumes `Conversation::take_recovery()`
(and clears the legacy `history_dropped` flag): `Recovery::Recovered` keeps
`history` at the restored boundary with no `history_reset` notice;
`Recovery::Reset` performs today's `history.clear()` + `history_reset = true`.
A committed-partial cancel also consumes its `Recovered` outcome. The added
unit test `engine::tests::qwen35_cancel_mid_prefill_recovers_without_history_reset_notice`
uses a synthetic Qwen3.5 fixture (1 DeltaNet + 1 attention layer, ChatML
specials with byte fallback, context 256): turn 1 commits, a long turn is
cancelled after the first 32-token prefill chunk, `take_history_reset()` is
false, the mirror stays at the committed boundary, and the next turn appends
to it.

### 7.3 Kernel chat (`kernel/src/chat_mode.rs`)

A `report_recovery(conv, reset_line)` helper prints the branch's existing
reset line only when `conv.take_recovery() == Some(Recovery::Reset)`;
otherwise it prints `BMLLM: CHAT recovered`. The prefill-failure, context-full,
decode-error, thermal-stop and finish-error branches call
`conv.discard_turn()` (or rely on the conversation's rollback, made
idempotent by the step-3 `Conversation::rollback` fix) before reporting. A
thermal stop still stops the turn and does not commit it.

### 7.4 Android engine (`platform/android/src/engine.rs`)

`SessionState`/`LiveMetrics` carry `recovery: Option<Recovery>`; `stats_json`
and `session_metrics_json` emit `"recovery":"recovered"|"reset"|null`
(`null` when nothing happened that turn). `generate()` consumes
`take_recovery()` and sets `history_reset = (recovery == Some(Reset))`.
`reset()` clears `recovery` and `history_reset`. No Kotlin change was needed:
the existing UI reset signal is still `history_reset`, which is now true only
for `Reset`, and the new field is available in the JSON stats/live payloads.
`recovery_tests::recovery_field_reports_recovered_and_reset` checks a normal
turn (`null`), a deterministic decode cancel via the token callback
(`committed_partial` + `recovered`), a refused-checkpoint prefill that does
not fit (`recovered`, no history dropped because no token was applied), and a
refused-checkpoint rollback after state advanced during decode (`reset`,
`history_reset:true`, position 0), plus the native reset clearing both fields.

### 7.5 Ledger scope (decision 2)

`platform/hosted/src/main.rs` (`bmllm run` memory output) and
`kernel/src/infer.rs` (`memory_ledger`) both call
`memory::fill_session_memory(&session, ..)` on a bare `Session` and do not
create a `Conversation`; therefore `fill_conversation_memory` does not apply
there and those two call sites were left unchanged. They have no conversation
checkpoint allocation to count. Android's `MemoryBreakdown.ledger` remains
`None`; TUI reports `EngineStats` memory fields rather than the category
ledger. Existing conversation-owning frontends can classify the snapshot by
calling `memory::fill_conversation_memory(&conversation, &mut bytes)` or
adding `conversation.checkpoint_memory_bytes()` to the `RecurrentState` +
`ConvHistory` entries.

### 7.6 Commands and results

All commands were run in the worktree on the host (macOS/arm64), after the
final edits:

| Command | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test -p inference-core` | pass: lib 32 passed / 3 ignored; conversation 11; naive_reference 8; op_counters 2; q4_0x4_repack 4; qwen35_parity 4; thinking_history 1 |
| `cargo test -p tui` | pass: lib 194 passed; engine_v2 14; phase14_audit_fuzz 9; real_bench 8; thinking_history 1 ignored (debug); doctests 0 |
| `tools/ci/nostd.sh kernel-clippy` | pass |
| `cd platform/android && cargo test --release` | pass: 5 passed (including `recovery_field_reports_recovered_and_reset`) |
| `cargo test --release -p inference-core --lib qwen35_real_model_recovery -- --ignored` | pass: 1 passed (real Qwen3.5 0.8B, 4-worker threaded pool) |
| `uptime` | load averages 3.53 3.49 3.95 |
| `tools/qemu-qwen35.sh` | NOT RUN: host load was >= 2 (not idle) |

The QEMU Qwen3.5 script was intentionally not run because the host was not
idle; it remains to be run on an idle host.
