//! Minimal flattened-device-tree scanner for `virtio,mmio` transports.
//!
//! Only what the virtual machine firmware needs: walk the FDT structure block,
//! track `#address-cells`/`#size-cells` per node, and collect the first `reg`
//! address of every node whose `compatible` list contains `"virtio,mmio"`.
//! Malformed input and truncation stop the scan without panicking; the parser
//! performs no allocation and touches at most `dtb` and the caller's output.
//!
//! Reference: Devicetree Specification v0.4, chapters 5 (header, structure
//! block, strings block, tokens).

const FDT_MAGIC: u32 = 0xd00d_feed;
const FDT_BEGIN_NODE: u32 = 1;
const FDT_END_NODE: u32 = 2;
const FDT_PROP: u32 = 3;
const FDT_NOP: u32 = 4;
const FDT_END: u32 = 9;
const MAX_DEPTH: usize = 8;

#[derive(Clone, Copy, Default)]
struct NodeState<'a> {
    compatible: Option<&'a [u8]>,
    reg: Option<&'a [u8]>,
    addr_cells: u32,
    size_cells: u32,
}

fn be32(dtb: &[u8], off: usize) -> Option<u32> {
    let b = dtb.get(off..off.checked_add(4)?)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn align4(n: usize) -> Option<usize> {
    n.checked_add(3).map(|v| v & !3)
}

fn cstr_at(dtb: &[u8], off: usize) -> Option<&[u8]> {
    let tail = dtb.get(off..)?;
    let end = tail.iter().position(|&b| b == 0)?;
    Some(&tail[..end])
}

fn compatible_matches(value: &[u8], wanted: &[u8]) -> bool {
    value.split(|&b| b == 0).any(|item| item == wanted)
}

fn reg_address(value: &[u8], addr_cells: u32) -> Option<u64> {
    let cells = addr_cells as usize;
    let mut addr = 0u64;
    for i in 0..cells {
        let word = be32(value, i * 4)?;
        addr = addr.checked_shl(32)? | word as u64;
        // The shift above over-shifts when addr_cells < 2 only for unused
        // leading cells; recompute the common cases exactly.
        if i == 0 && cells == 1 {
            return Some(word as u64);
        }
    }
    Some(addr)
}

/// Collects the MMIO base addresses of every `virtio,mmio` node into `out`.
///
/// Returns the number written. At most `out.len()` addresses are returned;
/// additional nodes are ignored.
pub fn find_virtio_mmio(dtb: &[u8], out: &mut [u64]) -> usize {
    let Some(magic) = be32(dtb, 0) else {
        return 0;
    };
    if magic != FDT_MAGIC {
        return 0;
    }
    let Some(totalsize) = be32(dtb, 4).map(|v| v as usize) else {
        return 0;
    };
    let Some(off_struct) = be32(dtb, 8).map(|v| v as usize) else {
        return 0;
    };
    let Some(off_strings) = be32(dtb, 12).map(|v| v as usize) else {
        return 0;
    };
    let Some(size_struct) = be32(dtb, 36).map(|v| v as usize) else {
        return 0;
    };
    let size = totalsize.min(dtb.len());
    let struct_end = off_struct
        .checked_add(size_struct)
        .map(|e| e.min(size))
        .unwrap_or(size);
    if off_struct >= struct_end || off_strings >= size {
        return 0;
    }

    let mut stack = [NodeState::default(); MAX_DEPTH];
    // Root defaults per the DT specification when the parent declares none.
    stack[0] = NodeState {
        addr_cells: 2,
        size_cells: 1,
        ..NodeState::default()
    };
    let mut depth = 0usize;
    let mut off = off_struct;
    let mut found = 0usize;

    while off < struct_end {
        let Some(token) = be32(dtb, off) else {
            break;
        };
        off += 4;
        match token {
            FDT_BEGIN_NODE => {
                if depth + 1 >= MAX_DEPTH {
                    break;
                }
                let Some(name) = cstr_at(dtb, off) else {
                    break;
                };
                let Some(next) = align4(off + name.len() + 1).filter(|&n| n <= struct_end) else {
                    break;
                };
                off = next;
                let parent = stack[depth];
                depth += 1;
                stack[depth] = NodeState {
                    addr_cells: parent.addr_cells,
                    size_cells: parent.size_cells,
                    ..NodeState::default()
                };
            }
            FDT_END_NODE => {
                if depth < stack.len() {
                    let node = stack[depth];
                    if node
                        .compatible
                        .is_some_and(|c| compatible_matches(c, b"virtio,mmio"))
                    {
                        if let Some(reg) = node.reg {
                            if let Some(addr) = reg_address(reg, node.addr_cells) {
                                if found < out.len() {
                                    out[found] = addr;
                                    found += 1;
                                }
                            }
                        }
                    }
                }
                depth = depth.saturating_sub(1);
            }
            FDT_PROP => {
                let (Some(len), Some(nameoff)) = (be32(dtb, off), be32(dtb, off + 4)) else {
                    break;
                };
                let len = len as usize;
                let data_start = off + 8;
                let Some(data_end) = data_start.checked_add(len).filter(|&e| e <= struct_end)
                else {
                    break;
                };
                let Some(next) = align4(data_end).filter(|&n| n <= struct_end) else {
                    break;
                };
                off = next;
                let Some(name) = cstr_at(dtb, off_strings.saturating_add(nameoff as usize)) else {
                    continue;
                };
                let Some(node) = stack.get_mut(depth) else {
                    continue;
                };
                let value = &dtb[data_start..data_end];
                match name {
                    b"compatible" => node.compatible = Some(value),
                    b"reg" => node.reg = Some(value),
                    b"#address-cells" if len >= 4 => {
                        node.addr_cells = be32(value, 0).unwrap_or(2);
                    }
                    b"#size-cells" if len >= 4 => {
                        node.size_cells = be32(value, 0).unwrap_or(1);
                    }
                    _ => {}
                }
            }
            FDT_NOP => {}
            FDT_END => break,
            _ => break,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::*;

    fn word(v: u32) -> [u8; 4] {
        v.to_be_bytes()
    }

    fn begin(block: &mut Vec<u8>, name: &str) {
        block.extend_from_slice(&word(FDT_BEGIN_NODE));
        block.extend_from_slice(name.as_bytes());
        block.push(0);
        while !block.len().is_multiple_of(4) {
            block.push(0);
        }
    }

    fn end(block: &mut Vec<u8>) {
        block.extend_from_slice(&word(FDT_END_NODE));
    }

    fn prop(block: &mut Vec<u8>, nameoff: u32, data: &[u8]) {
        block.extend_from_slice(&word(FDT_PROP));
        block.extend_from_slice(&word(data.len() as u32));
        block.extend_from_slice(&word(nameoff));
        block.extend_from_slice(data);
        while !block.len().is_multiple_of(4) {
            block.push(0);
        }
    }

    fn build() -> Vec<u8> {
        let strings = b"compatible\0reg\0#address-cells\0#size-cells\0";
        let compatible = 0u32;
        let reg = 11u32;
        let addr_cells = 15u32;
        let size_cells = 30u32;

        let mut block = Vec::new();
        begin(&mut block, "");
        prop(&mut block, addr_cells, &word(2));
        prop(&mut block, size_cells, &word(2));
        begin(&mut block, "virtio_mmio@a000000");
        prop(&mut block, compatible, b"virtio,mmio\0");
        prop(
            &mut block,
            reg,
            &[
                word(0),
                word(0x0a00_0000),
                word(0),
                word(0x200),
                word(0),
                word(0x0a00_0200),
                word(0),
                word(0x200),
            ]
            .concat(),
        );
        end(&mut block);
        begin(&mut block, "virtio_mmio@a000200");
        prop(&mut block, compatible, b"virtio,mmio\0");
        prop(
            &mut block,
            reg,
            &[word(0), word(0x0a00_0200), word(0), word(0x200)].concat(),
        );
        end(&mut block);
        begin(&mut block, "uart@9000000");
        prop(&mut block, compatible, b"ns16550a\0");
        prop(
            &mut block,
            reg,
            &[word(0), word(0x0900_0000), word(0), word(0x1000)].concat(),
        );
        end(&mut block);
        // Nested node to exercise the depth stack.
        begin(&mut block, "soc");
        prop(&mut block, addr_cells, &word(1));
        prop(&mut block, size_cells, &word(1));
        begin(&mut block, "virtio_mmio@0");
        prop(&mut block, compatible, b"other\0virtio,mmio\0");
        prop(&mut block, reg, &[word(0x0a00_0400), word(0x200)].concat());
        end(&mut block);
        end(&mut block);
        end(&mut block);
        block.extend_from_slice(&word(FDT_END));

        let off_struct = 40usize;
        let off_strings = off_struct + block.len();
        let total = off_strings + strings.len();
        let mut dtb = Vec::new();
        dtb.extend_from_slice(&word(FDT_MAGIC));
        dtb.extend_from_slice(&word(total as u32));
        dtb.extend_from_slice(&word(off_struct as u32));
        dtb.extend_from_slice(&word(off_strings as u32));
        dtb.extend_from_slice(&word(0)); // off_mem_rsvmap
        dtb.extend_from_slice(&word(17)); // version
        dtb.extend_from_slice(&word(16)); // last_comp_version
        dtb.extend_from_slice(&word(0)); // boot_cpuid
        dtb.extend_from_slice(&word(strings.len() as u32));
        dtb.extend_from_slice(&word(block.len() as u32));
        assert_eq!(dtb.len(), off_struct);
        dtb.extend_from_slice(&block);
        dtb.extend_from_slice(strings);
        dtb
    }

    #[test]
    fn finds_virtio_mmio_slots_and_skips_others() {
        let dtb = build();
        let mut out = [0u64; 8];
        let n = find_virtio_mmio(&dtb, &mut out);
        assert_eq!(n, 3);
        assert_eq!(out[0], 0x0a00_0000);
        assert_eq!(out[1], 0x0a00_0200);
        assert_eq!(out[2], 0x0a00_0400);
    }

    #[test]
    fn respects_output_capacity() {
        let dtb = build();
        let mut out = [0u64; 2];
        assert_eq!(find_virtio_mmio(&dtb, &mut out), 2);
        assert_eq!(out, [0x0a00_0000, 0x0a00_0200]);
    }

    #[test]
    fn rejects_bad_input_without_panicking() {
        let mut out = [0u64; 4];
        assert_eq!(find_virtio_mmio(&[], &mut out), 0);
        assert_eq!(find_virtio_mmio(&[0; 4], &mut out), 0);
        let mut dtb = build();
        dtb[0] = 0;
        assert_eq!(find_virtio_mmio(&dtb, &mut out), 0);
        let mut dtb = build();
        dtb.truncate(60);
        let _ = find_virtio_mmio(&dtb, &mut out);
    }

    #[test]
    fn truncation_never_reads_out_of_bounds() {
        let full = build();
        let mut out = [0u64; 4];
        for len in 0..full.len() {
            let _ = find_virtio_mmio(&full[..len], &mut out);
        }
    }
}
