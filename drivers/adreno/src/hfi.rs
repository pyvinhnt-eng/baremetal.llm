//! Host-firmware interface: message headers, the queue table, send and ack.
//!
//! `ADRENO-HARDWARE.md` section 5 gives the queue size, the padding word and the
//! handshake. The table, queue header, message header and ACK layouts are
//! Mesa's (`decode/crashdec-hfi.c`), and agree with dumps of two running GPUs
//! (`docs/phase26/BRINGUP-VALUES.md`). Neither is an A650, so the queue ids,
//! which differ between the two, stay an input.

use crate::bus::{wait_until, Block, Bus, Reg, Space};

pub const HOST2GMU_INTR_SET: Reg = Reg {
    block: Block::Gmu,
    offset: 0x1f994,
};
pub const GMU2HOST_INTR_CLR: Reg = Reg {
    block: Block::Gmu,
    offset: 0x1f991,
};
pub const GMU2HOST_INTR_INFO: Reg = Reg {
    block: Block::Gmu,
    offset: 0x1f992,
};
/// Message queue bit (Mesa `GMU_GMU2HOST_INTR_INFO.MSGQ`).
pub const MSGQ: u32 = 1;

pub const MSG_BW_TABLE: u8 = 3;
pub const MSG_PERF_TABLE: u8 = 4;
pub const MSG_START: u8 = 10;
pub const MSG_CORE_FW_START: u8 = 14;
pub const MSG_GX_BW_PERF_VOTE: u8 = 30;

/// Command queue index.
pub const CMD_QUEUE: u32 = 0;
/// Response queue index.
pub const RSP_QUEUE: u32 = 1;
/// Most queues; the third is for debug output.
pub const MAX_QUEUES: u32 = 3;
/// Dwords of one queue.
pub const QUEUE_DWORDS: u32 = 1024;
/// Bytes of the table and its three queues.
pub const TABLE_BYTES: u32 = 4096 * (MAX_QUEUES + 1);
/// Version of the queue table.
pub const VERSION: u32 = 0;
/// Receive and transmit watermarks.
pub const WATERMARK: u32 = 1;
/// Filler up to a multiple of four dwords.
pub const PAD: u32 = 0xfafa_fafa;
/// Largest message, header included: the size field has eight bits.
pub const MAX_DWORDS: u32 = 255;

const POLL_US: u32 = 100;
const ACK_TIMEOUT_US: u32 = 1_000_000;

/// Words of the table header; the queue headers follow it.
pub const TABLE_HEADER: u32 = 6;
/// Words of one queue header.
pub const QUEUE_HEADER: u32 = 12;
/// Words of a queue header.
pub const READ_AT: u32 = 10;
pub const WRITE_AT: u32 = 11;
/// Upper part of the queue type word; the low byte is the queue id.
const QUEUE_TYPE: u32 = 0xa00;

/// Id of an ACK from old firmware. Newer firmware repeats the id of the
/// message it answers (A690 recording; this phone's times out otherwise).
const MSG_ACK: u8 = 126;
/// ACK words: the header being acknowledged, then an error word.
const ACK_SENT_AT: u32 = 1;
const ACK_ERROR_AT: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HfiError {
    /// The queue ids or the table address are unusable.
    Layout,
    /// The payload does not fit a message.
    Length,
    /// The command queue has no room.
    Full,
    /// A queue index, a message header or an ACK is impossible.
    Corrupt,
    /// The ACK reported this error word.
    Rejected(u32),
    Timeout,
}

/// `seqnum<<20 | 0<<16 | dwords<<8 | id`.
pub const fn header(seq: u32, dwords: u32, id: u8) -> u32 {
    ((seq & 0xfff) << 20) | ((dwords & 0xff) << 8) | id as u32
}

/// The queues of one GMU boot.
#[derive(Debug)]
pub struct Hfi<'a> {
    table: u64,
    ids: &'a [u8],
    seq: u32,
}

impl<'a> Hfi<'a> {
    /// `ids` are the ids of the command queue, the response queue and, if the
    /// firmware has one, the debug queue.
    pub fn new(table: u32, ids: &'a [u8]) -> Result<Self, HfiError> {
        let distinct = ids.iter().enumerate().all(|(i, d)| !ids[..i].contains(d));
        if table == 0
            || !table.is_multiple_of(4096)
            || table.checked_add(TABLE_BYTES).is_none()
            || !(2..=MAX_QUEUES as usize).contains(&ids.len())
            || ids[0] != 0
            || !distinct
        {
            return Err(HfiError::Layout);
        }
        Ok(Hfi {
            table: u64::from(table),
            ids,
            seq: 0,
        })
    }

    fn table_word(&self, dword: u32) -> u64 {
        self.table + u64::from(dword) * 4
    }

    fn queue_field(&self, queue: u32, field: u32) -> u64 {
        self.table_word(TABLE_HEADER + queue * QUEUE_HEADER + field)
    }

    fn data(&self, queue: u32, index: u32) -> u64 {
        self.table + u64::from(queue + 1) * 4096 + u64::from(index % QUEUE_DWORDS) * 4
    }

    /// Write the table and the empty queues.
    pub fn init(&self, bus: &mut impl Bus) {
        let queues = self.ids.len() as u32;
        // The size is in bytes: both dumps have 120 for two queues.
        let bytes = (TABLE_HEADER + queues * QUEUE_HEADER) * 4;
        let head = [VERSION, bytes, TABLE_HEADER, QUEUE_HEADER, queues, queues];
        for (i, value) in (0u32..).zip(head) {
            bus.mem_write(Space::Gmu, self.table_word(i), value);
        }
        for (q, &id) in (0u32..).zip(self.ids) {
            let head: [u32; QUEUE_HEADER as usize] = [
                1, // status: in use
                self.data(q, 0) as u32,
                QUEUE_TYPE | u32::from(id),
                QUEUE_DWORDS,
                0, // message size: variable
                0, // dropped
                WATERMARK,
                WATERMARK,
                1, // receive request
                0, // transmit request
                0, // read index
                0, // write index
            ];
            for (field, value) in (0u32..).zip(head) {
                bus.mem_write(Space::Gmu, self.queue_field(q, field), value);
            }
        }
        bus.barrier();
    }

    /// Read and write index of a queue, both checked.
    fn indices(&self, bus: &mut impl Bus, queue: u32) -> Result<(u32, u32), HfiError> {
        let r = bus.mem_read(Space::Gmu, self.queue_field(queue, READ_AT));
        let w = bus.mem_read(Space::Gmu, self.queue_field(queue, WRITE_AT));
        if r >= QUEUE_DWORDS || w >= QUEUE_DWORDS {
            return Err(HfiError::Corrupt);
        }
        Ok((r, w))
    }

    /// Put a message in the command queue and ring the GMU. Returns its
    /// header.
    fn post(&mut self, bus: &mut impl Bus, id: u8, payload: &[u32]) -> Result<u32, HfiError> {
        let dwords = u32::try_from(payload.len())
            .ok()
            .and_then(|n| n.checked_add(1))
            .ok_or(HfiError::Length)?;
        let padded = dwords.checked_next_multiple_of(4).ok_or(HfiError::Length)?;
        // The size field does not count the padding.
        if dwords > MAX_DWORDS || padded >= QUEUE_DWORDS {
            return Err(HfiError::Length);
        }
        let (r, w) = self.indices(bus, CMD_QUEUE)?;
        let free = (r + QUEUE_DWORDS - w - 1) % QUEUE_DWORDS;
        if padded > free {
            return Err(HfiError::Full);
        }
        let head = header(self.seq, dwords, id);
        self.seq = (self.seq + 1) & 0xfff;
        for i in 0..padded {
            let value = match i {
                0 => head,
                _ => payload.get(i as usize - 1).copied().unwrap_or(PAD),
            };
            bus.mem_write(Space::Gmu, self.data(CMD_QUEUE, w + i), value);
        }
        bus.barrier();
        bus.mem_write(
            Space::Gmu,
            self.queue_field(CMD_QUEUE, WRITE_AT),
            (w + padded) % QUEUE_DWORDS,
        );
        bus.barrier();
        bus.write32(HOST2GMU_INTR_SET, 1);
        Ok(head)
    }

    /// Read the response queue until empty. `Some` when the ACK for `sent` was
    /// there, with its error word.
    fn drain(&mut self, bus: &mut impl Bus, sent: u32) -> Result<Option<u32>, HfiError> {
        let (mut r, w) = self.indices(bus, RSP_QUEUE)?;
        let mut answer = None;
        while r != w {
            let available = (w + QUEUE_DWORDS - r) % QUEUE_DWORDS;
            let head = bus.mem_read(Space::Gmu, self.data(RSP_QUEUE, r));
            let size = (head >> 8) & 0xff;
            let step = size.next_multiple_of(4);
            if size == 0 || step > available {
                return Err(HfiError::Corrupt);
            }
            // Type 1 and type 2 ACKs differ only in what follows the error.
            if [MSG_ACK, sent as u8].contains(&(head as u8)) && matches!((head >> 16) & 0xf, 1 | 2)
            {
                if ACK_ERROR_AT >= size {
                    return Err(HfiError::Corrupt);
                }
                let echoed = bus.mem_read(Space::Gmu, self.data(RSP_QUEUE, r + ACK_SENT_AT));
                // Only one message is ever outstanding.
                if echoed != sent || answer.is_some() {
                    return Err(HfiError::Corrupt);
                }
                answer = Some(bus.mem_read(Space::Gmu, self.data(RSP_QUEUE, r + ACK_ERROR_AT)));
            }
            r = (r + step) % QUEUE_DWORDS;
            bus.mem_write(Space::Gmu, self.queue_field(RSP_QUEUE, READ_AT), r);
        }
        Ok(answer)
    }

    /// Send one message and wait up to 1 s for its ACK. No retry.
    pub fn send(&mut self, bus: &mut impl Bus, id: u8, payload: &[u32]) -> Result<(), HfiError> {
        let sent = self.post(bus, id, payload)?;
        let mut result = Err(HfiError::Timeout);
        wait_until(bus, POLL_US, ACK_TIMEOUT_US, |bus| {
            if bus.read32(GMU2HOST_INTR_INFO) & MSGQ == 0 {
                return false;
            }
            // Clear before reading, so a message that lands meanwhile raises
            // the bit again.
            bus.write32(GMU2HOST_INTR_CLR, MSGQ);
            match self.drain(bus, sent) {
                Ok(None) => false,
                Ok(Some(0)) => {
                    result = Ok(());
                    true
                }
                Ok(Some(code)) => {
                    result = Err(HfiError::Rejected(code));
                    true
                }
                Err(e) => {
                    result = Err(e);
                    true
                }
            }
        });
        result
    }
}
