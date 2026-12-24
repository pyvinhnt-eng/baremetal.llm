# Phase 17 D — persistent application data (`crates/persist`)

See the evidence table for validation and integration status.

Scope: conversations, model selection, inference settings, UI preferences
(theme/font/layout), benchmark history, diagnostic logs. All of it is stored
through the frozen `storage_api::FileStore` (`write_atomic`, `read_all`,
`list`, `remove`, `create_dir_all`). No network. Nothing is read from or
written to Android app data; the Android edition may supply its own
`FileStore`, but this crate never opens a path itself.

## Layout (under the store root)

```
bmllm/
  settings.bin          kind=Settings   inference settings           (1 record)
  prefs.bin             kind=Prefs      theme, font, layout flags    (1 record)
  model.bin             kind=ModelSel   selected model identity      (1 record)
  conv/c<8 hex>.bin     kind=Conversation, one file per conversation (1 record)
  bench/b<8 hex>.bin    kind=BenchEntry, one file per result         (1 record)
  logs/l<8 hex>.bin     concatenated kind=LogRecord (6) frames, one    (N records)
                        file per append-style segment; no LogSegment kind
  quarantine/<name>     corrupt files moved aside (bounded)
```

All names satisfy `storage_api::validate_path` (`[A-Za-z0-9._-]`). The 8-hex
number is a conversation ID, benchmark sequence, or log segment sequence. The
next ID is one greater than the highest live ID, or 1 for an empty directory.
The store has one app-data writer at a time. The frozen contract guarantees
atomic file replacement and provides no multi-file transaction or writer lock.

Why one file per object: `write_atomic` replaces a whole file all-old-or-all-new,
so a torn write can only affect the object being written; every other
conversation/setting is untouched. The store has no `append`, so "append-only"
data is modelled as bounded segments: a log segment is rewritten with
`write_atomic` on each flush (segments are small, <= `log_segment_bytes`), and a
new segment starts when the current one would exceed that. Bench history is one
immutable file per entry (never rewritten).

## Record format (little endian)

```
offset size field
0      4    magic        "BMLP"
4      2    kind         1 Settings, 2 Prefs, 3 ModelSel, 4 Conversation,
                         5 BenchEntry, 6 LogRecord
6      2    version      schema version of this kind (starts at 1)
8      4    payload_len  bytes of payload (<= MAX_PAYLOAD, 1 MiB)
12     n    payload      kind-specific, hand-written, length-prefixed fields
12+n   4    crc32        IEEE CRC-32 (zlib.crc32) over bytes 0 .. 12+n
```

CRC-32 (not SHA-256): the threat is torn/bit-rotted media, not an adversary,
and the same CRC already guards the benchmark result frame. It is implemented
in the crate (no dependency). Strings are `u16 len + UTF-8`, with a `u32` length
for conversation message text. Integers have fixed widths except for token
counts and IDs, which use unsigned 32-bit LEB128.
Floats are stored as IEEE bit patterns, so they round-trip exactly.
Single-record files must contain exactly one record and no trailing bytes.
`logs/*.bin` contains concatenated records, each with its own CRC. Recovery
returns the valid prefix before the first damaged frame and keeps the entire
original segment in quarantine. A recognizable newer frame protects the segment
from recovery and eviction, including if an earlier frame is damaged.

## Versioning and migration

* Each kind has `CURRENT_VERSION` and a decoder for every version
  `1..=CURRENT`. Older versions are read and converted in memory. The next
  normal save writes the current version.
* A version greater than `CURRENT` is **refused**: `PersistError::NewerVersion
  { kind, found, supported }`, surfaced as "written by a newer build (v3, this
  build reads up to v2)". The file is left untouched. Loads record a
  `ReadOnlyNewer` issue, saves check the current on-disk version, and automatic
  history eviction skips newer files. Explicit deletion or a build that reads
  the newer schema is required to replace such data.
* Wrong magic or kind, bad length, bad CRC, truncated, invalid UTF-8, field out
  of range = `Corrupt`.
* Worked example (tested): Settings v1 -> v2. v2 added `stop_at_eos`; v1 files
  decode with `stop_at_eos = true`.

## Quotas (`Quotas`, all explicit; defaults)

| Category | Limit | Over limit |
|---|---|---|
| settings / prefs / model | 4 KiB / 4 KiB / 1 KiB per file | `QuotaExceeded` |
| conversations | 50 files, 256 KiB each, 4 MiB total | the one changed longest ago evicted, never the open one |
| bench history | 128 entries, 256 KiB total | oldest entry evicted |
| logs | 8 KiB per segment, 8 segments (64 KiB) | oldest segment evicted |
| quarantine | 16 files, 1 MiB total | file left in place, issue reported |

If an incoming write cannot fit with permitted eviction or exceed known
`free_bytes`, the call returns `Storage(QuotaExceeded)` before changing live
data. The free-space check budgets for a whole atomic replacement. Logs and
benchmark history remove the oldest eligible files after the new data has
been durably written, or on `gc`. Newer schemas still count toward quota.
An interruption after commit can temporarily leave extra history. Cleanup
errors are surfaced as `EvictionFailed` so the append can still return success.
Conversations are ordered by `updated`, not by number. The one being saved, the
open one, unreadable ones and those of a newer build are never evicted; if that
leaves too little room, the save fails with `QuotaExceeded`.

## Crash safety

Every save is one `write_atomic`, so after a crash at any write step each file
holds old-or-new contents. Multi-file operations are ordered so every
intermediate state is valid: bench/log append = write new, then evict old;
quarantine = copy to `quarantine/`, then remove the original or atomically
replace a log segment with its valid prefix. When a crash leaves both copies,
`gc` reuses the matching quarantine file and retries the repair.

## Corruption handling

`open` performs no I/O. Objects are validated when loaded. A corrupt file is
quarantined (copied under `quarantine/` then
removed) and reported as `Issue { path, kind: Quarantined(reason) }`; the
store keeps working with defaults for that object. If quarantining itself
fails (quota or device error) the file is left in place and ignored:
`Issue { kind: Ignored { reason, recovery } }`. Files too large for the record
format or without a complete readable copy also produce an `Ignored` issue.
A device error during read produces an `Io` issue and leaves the file in place.
Loads of single objects return `None` on missing or quarantined data. Use
`issues()` or `take_issues()` to distinguish the cases.

## Errors surfaced to the UI

`PersistError`: `Storage(StorageError)` (incl. `QuotaExceeded`, `ReadOnly`,
`Corrupt`, `Device`), `Corrupt(&'static str)`, `NewerVersion{..}`, `TooLarge`,
`NotFound`, `Invalid`. `IssueKind::ui_message()` and `PersistError::ui_message()`
give short, display-ready sentences. A read-only medium makes every save
return `ReadOnly`; loads still work.

## Adapters (`persist::adapters`)

The crate depends on `inference-core` (for `ChatTemplate` and `SamplerConfig`)
but not on `tui`; the TUI glue is a plain DTO so there is no dependency cycle.

* **Conversation**: `ConversationRecord { id, title, model_id, template
  (u8 id: 0 raw, 1 chatml, 2 zephyr = `inference_core::chat::ChatTemplate`),
  created, updated, messages[] { role u8 (0 system, 1 user, 2 assistant), text,
  token_ids[] }, tokens_saved, template_tokens[] }` (the last two since
  version 2; a version 1 chat can be shown but not continued). It stores text and token ids so history can be re-fed
  through `Conversation::begin_user_turn` / re-tokenized; the **KV cache is
  never stored**. Adapter methods: `ConversationRecord::new_chat`,
  `push_message`, `template` / `set_template`, `token_history` (concatenates
  per-message token ids in KV order, the shape `Engine::history_tokens` uses
  and what a restored session re-prefills), and `transcript()` (text-only
  system/user/assistant lines for the TUI; UI meta/warning/error lines are not
  persisted). `template_to_id` / `template_from_id` /
  `template_id_is_known` bridge to `ChatTemplate`; the stored id is always
  kept verbatim, and an unknown future id maps to `Raw` for display/replay.
* **Settings**: `InferenceSettings` has `to_sampler_config`,
  `apply_sampler_config` and `from_sampler_config` for
  `inference_core::SamplerConfig`. `persist::TuiSettings` is a flat DTO with
  the same fields as `tui::app::Settings`; `from_persisted(Option<InferenceSettings>,
  Option<UiPrefs>)` merges missing records from defaults and `to_persisted()`
  splits it back into the two records to save. Theme/font ids are in
  `adapters::theme_ids` / `adapters::font_ids` and match the TUI enum order:

| `tui::app::Settings` field | Persisted form |
|---|---|
| temperature, top_k, top_p, seed | `InferenceSettings` (same names; `top_k` is `u32`, TUI `usize` saturates) |
| context_len, max_new_tokens, workers, stop_at_eos | `InferenceSettings` same names (`u32`/`bool`) |
| backend (usize index) | `InferenceSettings::backend` (`u32` index; names may reorder, so Agent E should map by `backend_name` once available) |
| font (`FontChoice`) | `UiPrefs::font` u8: 0 auto, 1 small, 2 large (unknown -> default) |
| theme (`ThemeId`) | `UiPrefs::theme` u8: 0 phosphor-green, 1 amber-terminal, 2 monochrome, 3 cyberpunk (unknown -> default) |
| telemetry_refresh_ms, pacing_interval_s, keyboard_large_targets, split_pane, ui_enabled | `UiPrefs` (same names) |
| bench_model, warmup_runs, measured_runs, prompt_tokens, output_tokens | `UiPrefs` (same names) |
| model selection | `ModelSelection { model_id, quant, source, sha256_hex }` (not part of Settings) |

* **Bench history**: `BenchSummary` (model sha256 hex, quant, backend,
  workers, prompt/output tokens, median prefill and decode tok/s, ttft ms,
  evidence tag, build id, timestamp) distilled from `benchmark::BenchRecord`;
  the full result file is not duplicated (the crate does not depend on
  `benchmark`).
* **Logs**: `LogRecord { ts, level, text }`, text clipped to 240 bytes.

## Host inspection

`bmllm data <dir> list|show|gc` (platform/hosted) opens a directory with
`platform_hosted::FsFileStore`, a `std::fs` implementation of the frozen
`FileStore` contract. Every path goes through `storage_api::validate_path`
before any filesystem call; `write_atomic` writes a unique temporary file in
the destination directory, `sync_all`s it, renames it over the target and
flushes the parent directory, leaving no temporary file behind.

```
bmllm data <dir> list                                  summary per category + issues
bmllm data <dir> show [all|settings|prefs|model|conversations|benchmarks|logs|issues]
bmllm data <dir> show conversation <id>
bmllm data <dir> gc                                    apply quotas/eviction and retry repairs
```

`list` and `show` load objects through `persist::Store`, so corrupt records are
quarantined and reported while healthy categories keep printing. `show` prints
the decoded fields (including conversation text and token ids; timestamps are
caller-supplied because the crate has no clock). `gc` applies quotas/eviction,
retries interrupted quarantine repairs and prints the eviction counts and
remaining issues. Exit status is non-zero only for CLI usage errors, `gc`
failures (e.g. read-only medium) and I/O errors reading required objects.

## Test doubles

`persist::testing::MemStore` implements `FileStore` with a mutation counter and
`crash_at(n, outcome)`: the n-th write, remove, or directory creation is interrupted
(both outcomes are explored by the tests) and then every later call fails with
`Device`. `CorruptingStore` wraps any store and flips bits / truncates on read.
"Reopen" in tests is dropping the `Store` and constructing a new one over the
same backing `MemStore`.

## Evidence classes

| Item | Class |
|---|---|
| Record format, versioning, quotas and recovery design | SOURCE VERIFIED |
| Typed round trips, v1 migration, newer schema protection, corruption recovery, quotas and simulated reboot | HOST TESTED |
| Crash injection at every FileStore mutation in creation, replacement, history append and quarantine repair | HOST TESTED |
| Conversation / settings adapters (`adapters.rs`, `tests/adapters.rs`) | HOST TESTED |
| `std::fs` FileStore adapter (`platform/hosted/src/fs_store.rs`) and `bmllm data` CLI (`platform/hosted/src/data.rs`) including quarantine and gc paths | HOST TESTED |
| Torn writes at every FAT32 block boundary and raw-file reboot persistence over QEMU virtio-blk | HOST TESTED for filesystem torn-write recovery; EMULATED PASS for `tools/qemu-disk.sh` raw `selftest/persist.bin` across QEMU reboot |
| Wired `persist::Store` conversations/settings over the QEMU FAT32 `FileStore` across a simulated reboot | BLOCKED pending that integration |
| Physical storage | BLOCKED pending the orchestrator's approved test window |
