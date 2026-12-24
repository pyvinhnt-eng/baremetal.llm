//! PM4 encoding into a caller-supplied buffer.
//!
//! Header formulas: Mesa `common/freedreno_pm4.h`. Payload layouts: Mesa
//! `registers/adreno/adreno_pm4.xml`. Every packet is written whole or not at
//! all.

use crate::addr::DeviceAddr;

/// Why a packet was not written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pm4Error {
    /// The buffer has no room for the whole packet.
    Full,
    /// The payload length does not fit the header.
    Count,
    /// Register offset or opcode out of range.
    Id,
    /// An address is null, misaligned or above the address space.
    Address,
    /// A field value does not fit.
    Range,
}

/// Type4 header marker.
pub const TYPE4: u32 = 0x4000_0000;
/// Type7 header marker.
pub const TYPE7: u32 = 0x7000_0000;
/// Largest type4 payload (Mesa asserts `cnt < 0x7f`).
pub const TYPE4_MAX: usize = 0x7e;
/// Largest type7 payload.
pub const TYPE7_MAX: usize = 0x3fff;
/// Largest register offset.
pub const REG_MAX: u32 = 0x3_ffff;

/// Opcodes used by this crate (`adreno_pm4.xml`).
pub mod op {
    pub const NOP: u8 = 0x10;
    pub const WAIT_MEM_WRITES: u8 = 0x12;
    pub const WAIT_FOR_ME: u8 = 0x13;
    pub const WAIT_MEM_GTE: u8 = 0x14;
    pub const WAIT_FOR_IDLE: u8 = 0x26;
    pub const EXEC_CS: u8 = 0x33;
    pub const LOAD_STATE6_FRAG: u8 = 0x34;
    pub const WAIT_REG_MEM: u8 = 0x3c;
    pub const MEM_WRITE: u8 = 0x3d;
    pub const INDIRECT_BUFFER: u8 = 0x3f;
    pub const EVENT_WRITE: u8 = 0x46;
    pub const ME_INIT: u8 = 0x48;
    pub const CONTEXT_REG_BUNCH: u8 = 0x5c;
    pub const SET_MARKER: u8 = 0x65;
    pub const SET_SECURE_MODE: u8 = 0x66;
}

/// Events (`adreno_pm4.xml`).
pub mod event {
    pub const CACHE_FLUSH_TS: u8 = 0x04;
    pub const RB_DONE_TS: u8 = 0x16;
    pub const PC_CCU_INVALIDATE_DEPTH: u8 = 0x18;
    pub const PC_CCU_INVALIDATE_COLOR: u8 = 0x19;
    pub const CACHE_INVALIDATE: u8 = 0x31;
}

/// `RM6_COMPUTE`, the `CP_SET_MARKER` mode.
pub const RM6_COMPUTE: u32 = 8;

/// Odd parity of `v`, as in Mesa `pm4_odd_parity_bit`.
pub const fn odd_parity(mut v: u32) -> u32 {
    v ^= v >> 16;
    v ^= v >> 8;
    v ^= v >> 4;
    v &= 0xf;
    (!0x6996u32 >> v) & 1
}

/// Header of a register write of `count` registers starting at `reg`.
pub const fn type4_header(reg: u32, count: usize) -> Result<u32, Pm4Error> {
    if reg == 0 || reg > REG_MAX {
        return Err(Pm4Error::Id);
    }
    if count == 0 || count > TYPE4_MAX {
        return Err(Pm4Error::Count);
    }
    let c = count as u32;
    Ok(TYPE4 | c | (odd_parity(c) << 7) | (reg << 8) | (odd_parity(reg) << 27))
}

/// Header of an opcode packet with `count` payload dwords.
pub const fn type7_header(opcode: u8, count: usize) -> Result<u32, Pm4Error> {
    if opcode > 0x7f {
        return Err(Pm4Error::Id);
    }
    if count > TYPE7_MAX {
        return Err(Pm4Error::Count);
    }
    let c = count as u32;
    let o = opcode as u32;
    Ok(TYPE7 | c | (odd_parity(c) << 15) | (o << 16) | (odd_parity(o) << 23))
}

/// State kinds of `CP_LOAD_STATE6`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateType {
    Shader = 0,
    Constants = 1,
    Ubo = 2,
    Uav = 3,
}

/// `SB6_CS_TEX`, the state block of compute textures and samplers
/// (`adreno_pm4.xml`).
pub const SB6_CS_TEX: u32 = 5;

/// Where `CP_LOAD_STATE6` takes its data from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateSource {
    /// The data follows in the packet.
    Direct,
    /// The data is read from this address.
    Indirect(DeviceAddr),
}

/// The compute shader state block (`SB6_CS_SHADER`).
pub const SB6_CS_SHADER: u32 = 0xd;

/// First dword of `CP_LOAD_STATE6_FRAG` for the compute state block.
pub const fn load_state6_word0(
    ty: StateType,
    indirect: bool,
    dst_off: u32,
    num_unit: u32,
) -> Result<u32, Pm4Error> {
    if dst_off > 0x3fff || num_unit > 0x3ff {
        return Err(Pm4Error::Range);
    }
    let src = if indirect { 2 } else { 0 };
    Ok(dst_off | ((ty as u32) << 14) | (src << 16) | (SB6_CS_SHADER << 18) | (num_unit << 22))
}

/// A command stream being written into a caller's buffer.
#[derive(Debug)]
pub struct Stream<'a> {
    buf: &'a mut [u32],
    len: usize,
}

impl<'a> Stream<'a> {
    /// An empty stream over `buf`.
    pub fn new(buf: &'a mut [u32]) -> Self {
        Stream { buf, len: 0 }
    }

    /// Dwords written.
    pub fn len(&self) -> usize {
        self.len
    }

    /// True when nothing was written.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Dwords still free.
    pub fn remaining(&self) -> usize {
        self.buf.len() - self.len
    }

    /// The words written so far.
    pub fn words(&self) -> &[u32] {
        self.buf.get(..self.len).unwrap_or(&[])
    }

    /// Drop everything after the first `len` words.
    pub fn truncate(&mut self, len: usize) {
        self.len = self.len.min(len);
    }

    /// Reserve a header and `count` payload words and return the payload.
    fn reserve(&mut self, header: u32, count: usize) -> Result<&mut [u32], Pm4Error> {
        let end = self.len.checked_add(count + 1).ok_or(Pm4Error::Full)?;
        let slot = self.buf.get_mut(self.len..end).ok_or(Pm4Error::Full)?;
        let (head, body) = slot.split_first_mut().ok_or(Pm4Error::Full)?;
        *head = header;
        self.len = end;
        Ok(body)
    }

    fn packet(&mut self, header: u32, payload: &[u32]) -> Result<(), Pm4Error> {
        self.reserve(header, payload.len())?
            .copy_from_slice(payload);
        Ok(())
    }

    /// Type4: write consecutive registers starting at `reg`.
    pub fn regs(&mut self, reg: u32, values: &[u32]) -> Result<(), Pm4Error> {
        let h = type4_header(reg, values.len())?;
        self.packet(h, values)
    }

    /// Type7 with a ready payload.
    pub fn pkt7(&mut self, opcode: u8, payload: &[u32]) -> Result<(), Pm4Error> {
        let h = type7_header(opcode, payload.len())?;
        self.packet(h, payload)
    }

    /// Type7 whose payload word `i` is `f(i)`.
    pub fn pkt7_with(
        &mut self,
        opcode: u8,
        count: usize,
        mut f: impl FnMut(usize) -> u32,
    ) -> Result<(), Pm4Error> {
        let h = type7_header(opcode, count)?;
        for (i, w) in self.reserve(h, count)?.iter_mut().enumerate() {
            *w = f(i);
        }
        Ok(())
    }

    /// `CP_NOP` covering exactly `total` dwords, header included.
    pub fn nop(&mut self, total: usize) -> Result<(), Pm4Error> {
        let count = total.checked_sub(1).ok_or(Pm4Error::Count)?;
        self.pkt7_with(op::NOP, count, |_| 0)
    }

    /// `CP_SET_MARKER` with a mode.
    pub fn set_marker(&mut self, mode: u32) -> Result<(), Pm4Error> {
        self.pkt7(op::SET_MARKER, &[mode])
    }

    /// `CP_WAIT_FOR_IDLE`.
    pub fn wait_for_idle(&mut self) -> Result<(), Pm4Error> {
        self.pkt7(op::WAIT_FOR_IDLE, &[])
    }

    /// `CP_WAIT_MEM_WRITES`.
    pub fn wait_mem_writes(&mut self) -> Result<(), Pm4Error> {
        self.pkt7(op::WAIT_MEM_WRITES, &[])
    }

    /// `CP_WAIT_FOR_ME`.
    pub fn wait_for_me(&mut self) -> Result<(), Pm4Error> {
        self.pkt7(op::WAIT_FOR_ME, &[])
    }

    /// `CP_EXEC_CS` with the group counts.
    pub fn exec_cs(&mut self, groups: [u32; 3]) -> Result<(), Pm4Error> {
        let [x, y, z] = groups;
        self.pkt7(op::EXEC_CS, &[0, x, y, z])
    }

    /// `CP_MEM_WRITE` of `data` to `addr`.
    pub fn mem_write(&mut self, addr: DeviceAddr, data: &[u32]) -> Result<(), Pm4Error> {
        let bytes = (data.len() as u64).saturating_mul(4);
        if data.is_empty() || !addr.valid(bytes, 4) {
            return Err(Pm4Error::Address);
        }
        let count = data.len().checked_add(2).ok_or(Pm4Error::Count)?;
        self.pkt7_with(op::MEM_WRITE, count, |i| match i {
            0 => addr.lo(),
            1 => addr.hi(),
            _ => data.get(i - 2).copied().unwrap_or(0),
        })
    }

    /// `CP_EVENT_WRITE` without a memory write.
    pub fn event(&mut self, event: u8) -> Result<(), Pm4Error> {
        self.pkt7(op::EVENT_WRITE, &[u32::from(event)])
    }

    /// `CP_EVENT_WRITE` that writes `seqno` to `addr` when the event ends.
    /// `irq` sets bit 31.
    pub fn event_timestamp(
        &mut self,
        event: u8,
        addr: DeviceAddr,
        seqno: u32,
        irq: bool,
    ) -> Result<(), Pm4Error> {
        if !addr.valid(4, 4) {
            return Err(Pm4Error::Address);
        }
        let d0 = u32::from(event) | (u32::from(irq) << 31);
        self.pkt7(op::EVENT_WRITE, &[d0, addr.lo(), addr.hi(), seqno])
    }

    /// `CP_WAIT_REG_MEM` polling memory until `(*addr & mask) == reference`.
    pub fn wait_mem_eq(
        &mut self,
        addr: DeviceAddr,
        reference: u32,
        mask: u32,
        delay_cycles: u32,
    ) -> Result<(), Pm4Error> {
        if !addr.valid(4, 4) {
            return Err(Pm4Error::Address);
        }
        // FUNCTION = WRITE_EQ (3), POLL = POLL_MEMORY (1 << 4).
        let d0 = 3 | (1 << 4);
        let p = [d0, addr.lo(), addr.hi(), reference, mask, delay_cycles];
        self.pkt7(op::WAIT_REG_MEM, &p)
    }

    /// `CP_WAIT_MEM_GTE`: wait until `*addr >= reference`, signed.
    pub fn wait_mem_gte(&mut self, addr: DeviceAddr, reference: u32) -> Result<(), Pm4Error> {
        if !addr.valid(4, 4) {
            return Err(Pm4Error::Address);
        }
        self.pkt7(op::WAIT_MEM_GTE, &[0, addr.lo(), addr.hi(), reference])
    }

    /// `CP_INDIRECT_BUFFER` of `dwords` words at `addr`.
    pub fn indirect_buffer(&mut self, addr: DeviceAddr, dwords: u32) -> Result<(), Pm4Error> {
        if dwords == 0 || dwords > 0xf_ffff {
            return Err(Pm4Error::Range);
        }
        if !addr.valid(u64::from(dwords) * 4, 4) {
            return Err(Pm4Error::Address);
        }
        self.pkt7(op::INDIRECT_BUFFER, &[addr.lo(), addr.hi(), dwords])
    }

    /// `CP_ME_INIT` with the eight words of the bring-up document, section 7.
    pub fn me_init(&mut self) -> Result<(), Pm4Error> {
        self.pkt7(op::ME_INIT, &[0x2f, 0x3, 0x2000_0000, 0, 0, 0, 0, 0])
    }

    /// `CP_SET_SECURE_MODE` 0 (leave secure mode). Only valid after ZAP
    /// authentication succeeded.
    pub fn leave_secure_mode(&mut self) -> Result<(), Pm4Error> {
        self.pkt7(op::SET_SECURE_MODE, &[0])
    }

    /// `CP_LOAD_STATE6_FRAG` reading `num_unit` units from memory.
    /// Compute texture state from memory: samplers (`Shader` state) or
    /// texture descriptors (`Constants` state) of `SB6_CS_TEX`, as Mesa
    /// `fd6_texture.cc` loads them.
    pub fn load_texture_state(
        &mut self,
        ty: StateType,
        num_unit: u32,
        src: DeviceAddr,
    ) -> Result<(), Pm4Error> {
        if !src.valid(4, 16) {
            return Err(Pm4Error::Address);
        }
        if num_unit > 0x3ff {
            return Err(Pm4Error::Range);
        }
        let d0 = ((ty as u32) << 14) | (2 << 16) | (SB6_CS_TEX << 18) | (num_unit << 22);
        self.pkt7(op::LOAD_STATE6_FRAG, &[d0, src.lo(), src.hi()])
    }

    pub fn load_state_indirect(
        &mut self,
        ty: StateType,
        dst_off: u32,
        num_unit: u32,
        src: DeviceAddr,
    ) -> Result<(), Pm4Error> {
        if !src.valid(4, 4) {
            return Err(Pm4Error::Address);
        }
        let d0 = load_state6_word0(ty, true, dst_off, num_unit)?;
        self.pkt7(op::LOAD_STATE6_FRAG, &[d0, src.lo(), src.hi()])
    }

    /// `CP_LOAD_STATE6_FRAG` with `count` data words `f(i)` in the packet.
    pub fn load_state_direct(
        &mut self,
        ty: StateType,
        dst_off: u32,
        num_unit: u32,
        count: usize,
        mut f: impl FnMut(usize) -> u32,
    ) -> Result<(), Pm4Error> {
        let d0 = load_state6_word0(ty, false, dst_off, num_unit)?;
        let total = count.checked_add(3).ok_or(Pm4Error::Count)?;
        self.pkt7_with(op::LOAD_STATE6_FRAG, total, |i| match i {
            0 => d0,
            1 | 2 => 0,
            _ => f(i - 3),
        })
    }
}
