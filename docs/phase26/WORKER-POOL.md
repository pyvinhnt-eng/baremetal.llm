# Worker pool safety (Phase 26A)

The bare-metal pool is `platform/qemu-virt/src/worker.rs` (QEMU virt and
alioth). Its shared state is `crates/worker-sync`, which the kernel and the
host model both run.

## Faults fixed

| Fault | Before | Now |
|---|---|---|
| Lb-6, first run after bring-up | A secondary reported online, then read its starting epoch. A run in between looked old to it; the caller timed out after 5 s. | The core reads the submission word, then reports ready. |
| Same race after `handoff_main` (found in this task) | The old caller read its epoch after publishing the handoff, so the new caller's first run could be missed. | The old caller's starting word is taken before the target is told. |
| Lb-7, participant change | `set_participants` wrote a live mask at any time. | It takes the run lock (waits, bounded). Each submission carries its participants in the same word as its number. |
| Nested `run` | Spun 30 s on the run lock. | Panics at once: `WorkerPool::run is not re-entrant`. Same with one core. |
| Late secondary | A core online after its start timeout could be selected by `set_participants`. | Only cores bring-up admitted can take part. |
| Second `bring_up` | Overwrote the secondary mask and dropped running cores. | Keeps admitted cores. |
| MIDR at bring-up | Recorded after the core reported online. | Recorded before. |
| Lb-4, hosted pool | Nested `run` deadlocked. | Panics. A task may still use a different pool. |

Nested runs are refused rather than run inline: no caller needs them, and a
refusal behaves the same on every core count.

## Rules

* Lock states are free, running and configuring. `run` waits for configuring
  and panics on running.
* A core outside a submission never touches its job.
* The caller destroys the job only after every task is done and every
  participant of that submission has acknowledged.
* `set_participants` called from inside a task cannot succeed: it times out
  after 30 s and panics.
* `handoff_main` during a run panics.
* There is no cancellation inside the pool. A run finishes or the caller halts.

## Failure behaviour

| Event | Result |
|---|---|
| No task finishes for 30 s | Caller panics (`task completion`). |
| A participant does not acknowledge within 5 s | Caller panics (`secondary idle`). |
| Lock not free within 30 s | Panic (`run lock`). |
| Secondary does not start (200,000,000 spins) | Message printed; the core is left out. |
| Panic in a task on a secondary | That core halts; the caller then times out as above. |
| Panic in a task on the caller | The caller halts inside `run`. |

A panic never frees a job that another core may still read. The kernel is
built with `panic = "abort"` (`worker.rs` refuses to compile for bare metal
otherwise), so nothing unwinds, and the handler parks the core on the same
stack below the live frame. The task path allocates nothing and takes no lock.

## How it was checked

HOST TESTED, `cargo test -p worker-sync`:

* `tests/model.rs`: loom model of the protocol words and the job's lifetime.
  The job is a loom `UnsafeCell`, so destroying it too early, or a missing
  release/acquire edge, fails the test.
* `tests/old_protocol.rs`: the Lb-6 and Lb-7 orderings of commit 10ed6d1
  written directly on loom atomics. The tests pass because loom finds the fault.
* Each of these changes to the real crate made `tests/model.rs` fail:

| Change | Failing tests |
|---|---|
| `join` reports ready before reading the word | `first_run_after_ready_is_not_missed` |
| Old caller reads the word after publishing the handoff (changed in the test, where that step lives) | `first_run_after_handoff_is_not_missed` |
| `poll` reads the live participant mask | `excluded_core_skips_and_rejoins` |
| `acknowledge` uses `Relaxed` | three lifetime tests |

Limits of the model:

* loom remembers only the last access to each atomic, and after `yield_now` it
  does not explore every schedule. The first version of the two ordering tests
  passed on the old code for these reasons. They now have no wait loops, and
  `publish` never reads the word it writes. A new test needs the same check:
  break the code and see it fail.
* The three-thread participant test uses preemption bound 2; bound 3 did not
  finish in ten minutes.
* `wfe`/`sev`, the timeouts and `worker.rs` itself are not modelled.

EMULATED (QEMU 11.1.4, `-M virt`, not hardware): `tools/qemu-smoke.sh` passes;
`tools/qemu-infer.sh` gives the reference tokens at `-smp 1` and `-smp 4`.
Temporary kernel patches, not committed, showed that 2000 runs of 16 tasks each
lose none after `set_participants` with masks `0x4`, `0`, `0xff` and after
`handoff_main(3)`, and that a nested run panics with 1 and 4 cores.

CROSS-COMPILED: `tools/ci/nostd.sh all` passes, including alioth.
NOT TESTED: alioth hardware.

## Dispatch cost

EMULATED only; it says nothing about the phone. Mean time of one `run` with one
tiny task per worker, 2000 runs, five boots each (temporary patch, not
committed), in microseconds:

| Cores | Before (median, range) | After (median, range) |
|---|---|---|
| 4 | 33.2 (24.9 to 86.0) | 29.8 (24.9 to 50.3) |
| 8 | 54.3 (47.9 to 90.0) | 52.4 (52.0 to 64.9) |

The noise between boots is larger than any difference.

## Open

* Lb-5 (JNI): the session mutex is still held while the token callback runs
  (`platform/android/src/engine.rs`). Not changed: releasing it changes how a
  session is owned during generation. The app's callbacks do not re-enter.
* The start timeout is a spin count, so its length depends on core frequency.
* `loom` 0.7.2 is a new dev-dependency. `generator` is held at 0.8.8 in
  `Cargo.lock` because later releases need a newer Rust than 1.94.
  `cargo deny` was not run (not installed).
