//! Pure CPU topology parsers and MIDR part decoding.
//!
//! Platform crates feed raw register values / sysfs text into these helpers;
//! nothing here guesses an SoC table. Unknown or malformed input returns
//! `None` / `0` so callers display `N/A` instead of inventing core data.

/// ARM implementer code (MIDR_EL1[31:24]) per JEP106.
pub const IMPLEMENTER_ARM: u16 = 0x41;

/// Decodes `MIDR_EL1` / `/sys/.../midr_el1` into the implementer code.
pub const fn decode_midr_implementer(midr: u64) -> u16 {
    ((midr >> 24) & 0xff) as u16
}

/// Decodes `MIDR_EL1` / `/sys/.../midr_el1` into the part number.
pub const fn decode_midr_part_number(midr: u64) -> u16 {
    ((midr >> 4) & 0xfff) as u16
}

/// Decodes the architectural part name from `MIDR_EL1`.
///
/// Only ARM-implemented (`0x41`) parts with a known part number are named;
/// everything else is `None` (never guessed from the SoC name).
pub const fn decode_midr_part(midr: u64) -> Option<&'static str> {
    if decode_midr_implementer(midr) != IMPLEMENTER_ARM {
        return None;
    }
    match decode_midr_part_number(midr) {
        0xd03 => Some("Cortex-A53"),
        0xd05 => Some("Cortex-A55"),
        0xd07 => Some("Cortex-A57"),
        0xd08 => Some("Cortex-A72"),
        0xd09 => Some("Cortex-A73"),
        0xd0a => Some("Cortex-A75"),
        0xd0b => Some("Cortex-A76"),
        0xd0c => Some("Neoverse-N1"),
        0xd0d => Some("Cortex-A77"),
        0xd0e => Some("Cortex-A76AE"),
        0xd40 => Some("Neoverse-V1"),
        0xd41 => Some("Cortex-A78"),
        0xd44 => Some("Cortex-X1"),
        0xd46 => Some("Cortex-A510"),
        0xd47 => Some("Cortex-A710"),
        0xd48 => Some("Cortex-X2"),
        0xd49 => Some("Neoverse-N2"),
        0xd4d => Some("Cortex-A715"),
        0xd4e => Some("Cortex-X3"),
        0xd80 => Some("Cortex-A520"),
        0xd81 => Some("Cortex-A720"),
        0xd82 => Some("Cortex-X4"),
        0xd84 => Some("Neoverse-V3"),
        0xd87 => Some("Cortex-A725"),
        _ => None,
    }
}

/// Parses a sysfs hex value such as `"0x00000000410fd0d5\n"`.
pub fn parse_hex_u64(text: &str) -> Option<u64> {
    let t = text.trim();
    let hex = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X"))?;
    if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(hex, 16).ok()
}

/// Parses a sysfs MIDR file into the decoded part name.
pub fn parse_midr_part(text: &str) -> Option<&'static str> {
    decode_midr_part(parse_hex_u64(text)?)
}

/// Parses a sysfs frequency file (kHz integer) into kHz.
pub fn parse_khz(text: &str) -> Option<u32> {
    let t = text.trim();
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse::<u32>().ok()
}

/// Parses a sysfs CPU list (`"0-3,5"` or `"0"`) into ascending logical CPU
/// indices written to `out`, returning how many entries were written.
///
/// Malformed input fails closed (returns `0`, writing nothing) and the output
/// is always bounded by `out.len()`. Ranges larger than the remaining output
/// space are truncated at the capacity, never overflowing.
pub fn parse_cpu_list(text: &str, out: &mut [u16]) -> usize {
    let t = text.trim();
    if t.is_empty() {
        return 0;
    }
    let mut count = 0usize;
    for part in t.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return 0;
        }
        let (lo, hi) = match part.split_once('-') {
            Some((a, b)) => {
                let (Some(a), Some(b)) = (parse_cpu_index(a), parse_cpu_index(b)) else {
                    return 0;
                };
                if a > b {
                    return 0;
                }
                (a, b)
            }
            None => {
                let Some(v) = parse_cpu_index(part) else {
                    return 0;
                };
                (v, v)
            }
        };
        let mut cpu = lo;
        loop {
            if count < out.len() {
                out[count] = cpu;
                count += 1;
            }
            if cpu == hi {
                break;
            }
            let Some(next) = cpu.checked_add(1) else {
                return 0;
            };
            cpu = next;
        }
    }
    count
}

fn parse_cpu_index(text: &str) -> Option<u16> {
    let t = text.trim();
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse::<u16>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_known_arm_parts_only() {
        // Cortex-A77 (Snapdragon 870 prime/perf), implementer 0x41 part 0xd0d.
        let a77 = (0x41u64 << 24) | (0xd0du64 << 4) | 0x2;
        assert_eq!(decode_midr_part(a77), Some("Cortex-A77"));
        let a55 = (0x41u64 << 24) | (0xd05u64 << 4);
        assert_eq!(decode_midr_part(a55), Some("Cortex-A55"));
        let a57 = (0x41u64 << 24) | (0xd07u64 << 4);
        assert_eq!(decode_midr_part(a57), Some("Cortex-A57"));
        // Unknown ARM part number -> None.
        let unknown = (0x41u64 << 24) | (0xfffu64 << 4);
        assert_eq!(decode_midr_part(unknown), None);
        // Other implementers are not decoded from an ARM table.
        let apple = (0x61u64 << 24) | (0x002u64 << 4);
        assert_eq!(decode_midr_implementer(apple), 0x61);
        assert_eq!(decode_midr_part(apple), None);
    }

    #[test]
    fn parses_sysfs_text_strictly() {
        assert_eq!(parse_hex_u64("0x00000000410fd0d5\n"), Some(0x410f_d0d5));
        assert_eq!(parse_hex_u64("410FD0D5"), None); // requires 0x prefix
        assert_eq!(parse_hex_u64(""), None);
        assert_eq!(parse_hex_u64("nope"), None);
        assert_eq!(parse_midr_part("0x410fd0d5\n"), Some("Cortex-A77"));
        assert_eq!(parse_midr_part("garbage"), None);
        assert_eq!(parse_khz(" 2419200\n"), Some(2_419_200));
        assert_eq!(parse_khz("-1"), None);
        assert_eq!(parse_khz(""), None);
        assert_eq!(parse_khz("1800000kHz"), None);
    }

    #[test]
    fn parses_bounded_cpu_lists() {
        let mut out = [0u16; 16];
        assert_eq!(parse_cpu_list("0-3,5,7-9\n", &mut out), 8);
        assert_eq!(&out[..8], &[0, 1, 2, 3, 5, 7, 8, 9]);
        // Capacity bound truncates without overflow.
        let mut small = [0u16; 3];
        assert_eq!(parse_cpu_list("0-7", &mut small), 3);
        assert_eq!(small, [0, 1, 2]);
        // Malformed input fails closed.
        assert_eq!(parse_cpu_list("3-1", &mut out), 0);
        assert_eq!(parse_cpu_list("0-", &mut out), 0);
        assert_eq!(parse_cpu_list("0,,2", &mut out), 0);
        assert_eq!(parse_cpu_list("", &mut out), 0);
        assert_eq!(parse_cpu_list("abc", &mut out), 0);
        let mut one = [99u16; 1];
        assert_eq!(parse_cpu_list("4", &mut one), 1);
        assert_eq!(one, [4]);
    }
}
