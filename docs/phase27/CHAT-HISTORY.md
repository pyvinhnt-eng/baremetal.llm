# Chat history

History, on the Chat page, lists the saved chats, the one changed last first. A tap opens a chat; the next message
continues it. Delete needs a second tap.

## What is kept
- The text, and the token ids that went through the model (`crates/persist`, record version 2, see
  [`../phase17/persistence.md`](../phase17/persistence.md)). The model state (KV cache) is not kept: the model reads
  the old turns again with the next message, which shows its progress and can be stopped.
- At most 50 chats and 4 MiB. Beyond that the oldest are deleted.
- Read only, with the reason shown: a chat from another model, one saved by an older version, and one longer than the
  context length.
- A message stopped before the model answered is not kept.

## Where
- With a disk (QEMU): on the disk, as before.
- On the phone: in memory only, **lost at a restart**. The phone's storage is never written. `bmllm.history=ram` does
  the same in QEMU.

## Saving to a computer
Over the USB console, with the touch interface running and no reply being written:

    tools/alioth-chats.py save my-chats.bmc
    tools/alioth-chats.py load my-chats.bmc     # after a restart

The file holds the chats unencrypted; it is readable only by its owner and never replaces a file. Loading adds chats,
replaces none, and skips those already there. Each record has a checksum, tested on both sides; a lost or damaged line
refuses that chat. The lines are described in `crates/tui/src/transfer.rs`.

Two identical chats in a file are loaded as one.

## Tested
BARE-METAL HARDWARE VERIFIED on the POCO F3, full Loyal, CPU and GPU, 2026-12-24, by commands over USB, not by hand:
- A chat of two turns, reopened from History after another chat, gave the same 185 tokens after its third question as
  the same chat without a break. It took 58 s instead of 46 s, as the old turns are read again.
- Save, restart, load: every distinct chat came back with the same text and tokens. Loading twice added nothing.
- Stop while the old turns are read: idle in 0.06 s, the chat unchanged, and it continued afterwards.
- Read gap over whole replies (p50 / p95 / max) at most 15 / 35 / 64 ms; Phase 27 had 13 / 28 / 87 ms. Longest time from
  reading a tap to the drawn page: 50 ms. Decode 2.7 tok/s.

EMULATED (QEMU): continuing a chat from the disk after a restart (`tools/qemu-tui-persist.sh`), the touch scenario in
two screen sizes, Stop inside a step.

HOST TESTED: limits, deletion, damaged records, lost or damaged lines, chats of another model or an older version.

PENDING: taps by hand, and a full list of 50 chats on the phone.
