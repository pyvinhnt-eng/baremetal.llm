# Shared device memory (26E)

Crate: `crates/device-memory` (`no_std`, no `alloc`, no `unsafe`, no register
access). One `Pool` is one device address space over one reserved, physically
contiguous region. GPU and DSP each get their own.

**Status: HOST TESTED against SIMULATED memory, CROSS-COMPILED for
`aarch64-unknown-none`. Not wired into the kernel. NOT TESTED on hardware.**

## Reuse

* From `backend-api`: `Alignment`, `FenceId`, `Timeout`, `TickClock`, and
  `BackendError` (through `MemError::to_backend_error`). `backend-api` needs no
  change: a backend keeps a `Pool` and maps its `TensorHandle`s to buffer tokens.
* Quarantine follows the rule in `inference-core/src/quarantine.rs`: only a
  confirmed completion or a confirmed reset releases memory. That depot covers
  backend state; this crate covers the memory below it.
* Ledger: `Pool::footprint` gives the bytes to admit before `allocate`;
  `Pool::accounting` reports live, peak, quarantined and table bytes. The bytes
  belong to `BackendBuffers` (class `DmaBuffer` in the Phase 21 sidecar). No
  ledger category changes.
* `paged-weights` frames are not device buffers. Copy them into a pool buffer.
* `crates/qcom-ipc` has similar address types and a DMA ownership model. It is
  GPL-derived: nothing here was copied from it, and this crate does not depend
  on it.
* The USB DMA pool (Normal-NC memory with the SMMU bypassed) is not the model
  here.

## Addresses

`CpuVirt`, `PhysAddr` and `Iova` are separate types with no conversion between
them. A `Region` states which physical range a virtual range maps; the platform
vouches for it. Only a `DeviceBuffer` exposes its `Iova`. IOVA 0 is never
allocated.

## Placement and guard pages

`allocate` picks the IOVA and keeps one unmapped page on both sides.
`allocate_at` takes an exact IOVA, for layouts such as the GMU's
(`ADRENO-HARDWARE.md` section 2). It is all or nothing, stays inside the pool's
window, and returns `Overlap` for a range that touches a buffer or the guard
page of an automatically placed one.

A fixed buffer reserves no guard of its own. Unmapped pages around it fault, but
a second `allocate_at` may start exactly where the first ends, and then **there
is no guard between those two**: an overrun runs into the neighbour. `allocate`
never places a buffer there. Fixed buffers may also sit at the very end of the
window. Make fixed allocations before automatic ones, so that an automatic
buffer does not already hold a needed address. For the GMU, configure the window
as `0x1000` to `0x80000000`.

## Ownership transfers

The device is assumed not cache coherent. Maintenance is complete only when the
following barrier returns. Buffers are page aligned and page sized, so line
rounding never reaches another buffer.

| Transfer | Call | Cache maintenance | Barrier | Condition |
|---|---|---|---|---|
| free memory → CPU | `allocate` | zero, then clean+invalidate the buffer; clean every written table entry | `MaintenanceDone` after each | mapping is all or nothing |
| CPU → device, `ToDevice` | `to_device` | clean | `MaintenanceDone` | pool healthy |
| CPU → device, `FromDevice` or `Bidirectional` | `to_device` | clean+invalidate | `MaintenanceDone` | pool healthy |
| device starts work | `submit`, then doorbell | none | `BeforeDeviceStart` before the doorbell | buffers device-owned |
| completion observed | `wait` returns `Ok` | none | `AfterDeviceDone` | driver reports `Complete` |
| device → CPU, only `ToDevice` since the last whole-buffer invalidate | `to_cpu`, `to_cpu_range` | none | none (`wait` already ordered it) | no unconfirmed submission |
| device → CPU, after any `FromDevice` or `Bidirectional` | `to_cpu`, `to_cpu_range` | invalidate (whole buffer or range) | `MaintenanceDone` | no unconfirmed submission |
| CPU → free memory | `free` | clean cleared table entries | `MaintenanceDone`, then TLB invalidate | TLB invalidate confirmed, else quarantine |
| device → quarantine | `abandon`, failed fence, `remove_device` | none | none | pool refuses new work |
| CPU → quarantine | `free` with unconfirmed TLB invalidate | (done above) | (done above) | pool refuses new work |
| quarantine or in flight → free memory | `recover` | clean cleared table entries | `MaintenanceDone` | reset confirmed, then TLB invalidate confirmed |

### Sub-ranges

`to_cpu_range` moves the whole buffer to the CPU but maintains and exposes only
one byte range. `read` and `write` outside it are refused, and the next
`to_device` cleans (or clean+invalidates) only that range. Rounding to cache
lines cannot lose data: no byte outside the range can be dirty. If the device
has written the buffer, a later full `to_cpu` still invalidates everything, even
after `ToDevice` transfers in between.

### What the platform must implement

`PlatformMemory`:

| Method | AArch64 |
|---|---|
| `clean` | `dc cvac` over the lines |
| `invalidate` | `dc ivac` |
| `clean_invalidate` | `dc civac` |
| all three `barrier` kinds | `dsb sy` |

`platform/alioth/src/mmu.rs` has `dc cvac` and `dc civac` with `dsb ish`. It has
no `dc ivac`, and `ish` does not cover an observer outside the inner shareable
domain. Both are needed before a device uses this.

`DeviceControl`: `poll` (report `Complete` only when the device will not touch
the buffers again), `invalidate_tlb` and `stop_and_reset` (return `true` only on
confirmation, within the timeout).

## Fences and failure

* `wait` is bounded by clock ticks, and by `MAX_STALLED_POLLS` if the clock stops.
  A timeout releases nothing; the fence stays pending.
* A submission references at most 16 buffers (`MAX_FENCE_REFS`).
* Cancelling means waiting for completion, or `abandon`.
* A `recover` or `shutdown` whose reset or TLB invalidation is not confirmed
  faults the pool: no new work until a later `recover` succeeds.
* `Pool::new` stops the device before it writes the tables, so it is safe to
  repeat over the same region.
* Dropping a pool frees nothing by itself. The region stays reserved.

## Page tables

VMSAv8-64 long-descriptor format, 4 KiB granule, levels 1 to 3 (39-bit input),
40-bit output, 4 KiB pages and 2 MiB blocks. This is the AArch64 translation
table format of an SMMUv2 context bank.

Sources:

* Both SM8250 SMMUs are `arm,mmu-500`: `adreno_smmu` at `0x3da0000` and
  `apps_smmu` at `0x15000000`. SOURCE VERIFIED in
  `arch/arm64/boot/dts/qcom/sm8250.dtsi` (BSD-3-Clause), torvalds/linux tag
  v6.12 (commit `adc218676eef25575469234709c2d87185ca223a`), lines 3045-3048
  and 5852-5854, file SHA-256
  `8735b5d8bb61d6a3a579e5b088ff2a719132266cef57c91c319ec19e12770499`.
* Table format: Arm IHI 0062 (SMMU architecture, v2) and Arm DDI 0487
  (descriptors). These two documents were not re-read for this task. The bit
  positions agree with `platform/alioth/src/mmu.rs`.

The writer never overwrites a valid entry. A table emptied by `unmap` is not
reused until a TLB invalidation is confirmed. Every written entry is cleaned,
even though the device tree marks the GPU SMMU `dma-coherent`.

## Tests

`cargo test -p device-memory`. The simulator keeps a write-back CPU cache apart
from RAM; the device sees only RAM, walks the tables there and keeps a TLB.
Maintenance takes effect at a barrier. It can evict dirty lines and fetch
speculatively. Tests remove the clean, the invalidate, the barrier, the table
clean and the TLB invalidate in turn, and each removal is visible.

| Section 9 case | Test (`tests/lifecycle.rs` unless stated) |
|---|---|
| stale handles | `stale_handles_from_another_pool_are_refused`, `fences_are_not_reused_by_a_later_pool`, recovery test |
| double free | compile-fail doctest in `lib.rs`; `double_free_at_the_allocator_is_refused` |
| partial mappings | `partial_mappings_are_all_or_nothing` |
| timeout while DMA is active | `timeout_with_dma_active_releases_nothing` |
| mapping failures | `mapping_failures_leave_nothing_behind` |
| incorrect alignment | `bad_alignment_and_ranges` |
| overlapping regions | `overlapping_and_excluded_regions_are_refused` |
| cancellation | `cancellation_with_confirmed_completion_keeps_the_pool_healthy`, recovery test |
| recovery | `abandoned_and_failed_work_is_quarantined_until_a_confirmed_reset`, `unconfirmed_tlb_invalidation_quarantines_the_memory` |
| device removal | `device_removal` |
| repeated initialization | `repeated_setup_and_teardown_leaks_nothing`, `a_new_pool_needs_a_confirmed_reset` |
| memory reclamation | `repeated_setup_and_teardown_leaks_nothing` |

Fixed addresses: `fixed_addresses_like_the_gmu_layout`, `fixed_address_checks`,
`a_fixed_mapping_that_runs_out_of_tables_keeps_nothing`. Unconfirmed reset:
`an_unconfirmed_recover_faults_a_healthy_pool`,
`a_shutdown_with_an_unconfirmed_reset_faults_the_pool`. Sub-ranges:
`tests/coherency.rs`.

`tests/property.rs`: 300 seeds of the range allocator (guarded and fixed
placement) and 80 seeds of mixed `allocate`/`allocate_at` against brute-force
models, and 60 seeds of map/unmap against a page model. These are fixed
seeded generators, not a property-testing library.

The simulator has no timing, no walk cache and no real memory ordering. It
cannot show that the barrier or cache instructions chosen on hardware are right.

## Open

* No SMMU register code: stream IDs, context banks, `TTBR0`, `TCR`, `MAIR`,
  ASID and the TLB invalidate sequence. Whether the firmware lets the kernel
  program either SMMU for these devices is NOT TESTED.
* No `PlatformMemory` implementation and no reserved region on alioth. The
  platform must pass its exclusions (kernel, DTB, framebuffer, ramoops, USB DMA
  pool) in `PoolConfig::exclusions`; the pool cannot discover them.
* A buffer cannot be shared between two pools (GPU and DSP at once).
* The first `to_device` after `allocate` maintains the whole buffer; only
  buffers that went through `to_cpu_range` use a range. One range at a time.
* `allocate` zeroes through the CPU, which costs time on multi-gigabyte buffers.
  It is a setup call; `to_device`, `submit`, `wait` and `to_cpu` use fixed
  storage.
* A pool is single-threaded (`&mut self`).
