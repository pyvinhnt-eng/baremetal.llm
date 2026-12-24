//! Stream decoder and checker, for tests and host tools.

use crate::pm4::{op, type4_header, type7_header, TYPE4, TYPE7};

/// One decoded packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packet<'a> {
    /// Type4: consecutive registers from `reg`.
    Regs { reg: u32, values: &'a [u32] },
    /// Type7.
    Op { opcode: u8, payload: &'a [u32] },
}

/// Why a stream is wrong, at a dword offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// Not a type4 or type7 header, or bad parity or reserved bits.
    Header(usize),
    /// The payload runs past the end.
    Truncated(usize),
    /// The payload length is wrong for the opcode.
    Length(usize),
}

/// Decode the packet at `at`; returns it and the next offset.
pub fn packet(words: &[u32], at: usize) -> Result<(Packet<'_>, usize), DecodeError> {
    let header = *words.get(at).ok_or(DecodeError::Truncated(at))?;
    let (count, rebuilt, opcode, reg) = match header & 0xf000_0000 {
        TYPE4 => {
            let count = (header & 0x7f) as usize;
            let reg = (header >> 8) & 0x3_ffff;
            (count, type4_header(reg, count), None, reg)
        }
        TYPE7 => {
            let count = (header & 0x3fff) as usize;
            let o = ((header >> 16) & 0x7f) as u8;
            (count, type7_header(o, count), Some(o), 0)
        }
        _ => return Err(DecodeError::Header(at)),
    };
    if rebuilt != Ok(header) {
        return Err(DecodeError::Header(at));
    }
    let next = at + 1 + count;
    let body = words.get(at + 1..next).ok_or(DecodeError::Truncated(at))?;
    let p = match opcode {
        Some(opcode) => Packet::Op {
            opcode,
            payload: body,
        },
        None => Packet::Regs { reg, values: body },
    };
    Ok((p, next))
}

fn length_ok(opcode: u8, p: &[u32]) -> bool {
    let n = p.len();
    match opcode {
        op::NOP => true,
        op::WAIT_FOR_IDLE | op::WAIT_FOR_ME | op::WAIT_MEM_WRITES => n == 0,
        op::SET_MARKER | op::SET_SECURE_MODE => n == 1,
        op::EXEC_CS | op::WAIT_MEM_GTE => n == 4,
        op::WAIT_REG_MEM => n == 6,
        op::INDIRECT_BUFFER => n == 3,
        op::ME_INIT => n == 8,
        op::MEM_WRITE => n >= 3,
        op::EVENT_WRITE => n == 1 || n == 4,
        op::CONTEXT_REG_BUNCH => n > 0 && n.is_multiple_of(2),
        op::LOAD_STATE6_FRAG => match p.first() {
            // Indirect: just the address. Direct: constants are num_unit
            // vec4s, a UBO descriptor two dwords per unit.
            Some(&d0) if n >= 3 => {
                let units = (d0 >> 22) as usize;
                match ((d0 >> 16) & 3, (d0 >> 14) & 3) {
                    (2, _) => n == 3,
                    (0, 1) => n == 3 + units * 4,
                    (0, 2) => n == 3 + units * 2,
                    _ => false,
                }
            }
            _ => false,
        },
        _ => false,
    }
}

/// Call `each` for every packet of a stream, checking headers and lengths.
pub fn check<'a>(words: &'a [u32], mut each: impl FnMut(Packet<'a>)) -> Result<(), DecodeError> {
    let mut at = 0;
    while at < words.len() {
        let (p, next) = packet(words, at)?;
        if let Packet::Op { opcode, payload } = p {
            if !length_ok(opcode, payload) {
                return Err(DecodeError::Length(at));
            }
        }
        each(p);
        at = next;
    }
    Ok(())
}
