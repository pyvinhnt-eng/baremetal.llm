//! Minimal RPMh client: command-DB lookup and active-only TCS writes from the
//! application processor's RSC, enough to vote PMIC LDO rails (touch power).
//!
//! Register and format facts are from mainline Linux (GPL-2.0, read as
//! documentation only; no code copied), see `docs/provenance.md`:
//!
//! * `drivers/soc/qcom/cmd-db.c`: header `{ version: u32, magic: [db 30 03
//!   0c], rsc_hdr[8], checksum: u32, reserved: u32, data[] }`; `rsc_hdr` is
//!   eight little-endian u16 `{ slv_id, header_offset, data_offset, cnt,
//!   version, reserved[3] }`; entries at `data + header_offset` are 24 bytes
//!   `{ id: [u8; 8], priority: [u32; 2], addr: u32, len: u16, offset: u16 }`;
//!   a slave with `slv_id == 0` ends the list.
//! * `drivers/soc/qcom/rpmh-rsc.c`: DRV version at `drv_base + 0` (major
//!   `[23:16]`, minor `[15:8]`); TCS registers at `drv_base + tcs_offset +
//!   tcs_stride * tcs_id + reg`; commands at `+ cmd_stride * cmd_id`; v2.x:
//!   stride 672, cmd stride 20, IRQ_STATUS 0x04, IRQ_CLEAR 0x08, CONTROL 0x14,
//!   CMD_ENABLE 0x1c, MSGID 0x30, ADDR 0x34, DATA 0x38, CMD_STATUS 0x3c; v3.x:
//!   cmd stride 24, CONTROL 0x24, CMD_ENABLE 0x2c, MSGID 0x34, ADDR 0x38, DATA
//!   0x3c, CMD_STATUS 0x40. `MSGID = 8 | WRITE (bit 16) | RESP_REQ (bit 8)`;
//!   `CMD_STATUS` completion is bit 16; `CONTROL` AMC enable bit 16, trigger
//!   bit 24 (clear trigger, clear enable, set enable, set enable|trigger).
//! * `include/dt-bindings/soc/qcom,rpmh-rsc.h`: TCS types SLEEP 0, WAKE 1,
//!   ACTIVE 2, CONTROL 3; the DT `qcom,tcs-config` lists (type, count) in TCS
//!   id order.
//! * `drivers/regulator/qcom-rpmh-regulator.c`: VRM registers `addr + 0x0`
//!   voltage in mV, `+ 0x4` enable, `+ 0x8` mode; PMIC5 LDO mode HPM = 7.
//! * `drivers/soc/qcom/cmd-db.c` aux data: at `data + data_offset + offset`,
//!   `len` bytes; for a Bus Clock Manager (BCM) `drivers/interconnect/qcom/
//!   icc-rpmh.h` `struct bcm_db { unit: u32, width: u16, vcd: u8, reserved }`.
//! * `include/soc/qcom/tcs.h` `BCM_TCS_CMD`: commit bit 30, valid bit 29,
//!   `vote_x` (average) `[27:14]`, `vote_y` (peak) `[13:0]`;
//!   `bcm-voter.c`: `vote_y = peak_bytes_per_s * width / buswidth / unit`,
//!   commit only on the last command of each VCD; `sm8250.c`: MC0 = `ebi`
//!   (buswidth 4), SH0 = `qns_llcc` (16), SH4 = `chm_apps` (32), ACV is an
//!   enable mask of BIT(3).
//!
//! alioth live DT: `apps_rsc` `drv-2` at `0x18220000`, `qcom,tcs-offset =
//! 0xd00`, `qcom,tcs-config = <2 2 0 3 1 3 3 1>` (two ACTIVE TCSes first, ids
//! 0-1); `cmd_db` reserved memory at `0x80860000` (`0x20000` bytes).

/// alioth apps RSC DRV-2 base (`reg-names = "drv-2"`).
pub const ALIOTH_APPS_RSC_DRV2: usize = 0x1822_0000;
/// alioth apps RSC `qcom,tcs-offset`.
pub const ALIOTH_TCS_OFFSET: usize = 0xd00;
/// First ACTIVE TCS id on alioth (`qcom,tcs-config` starts with `2 2`).
pub const ALIOTH_ACTIVE_TCS: usize = 0;
/// alioth `cmd_db` reserved-memory region.
pub const ALIOTH_CMD_DB_BASE: usize = 0x8086_0000;
pub const ALIOTH_CMD_DB_SIZE: usize = 0x2_0000;

const CMD_DB_MAGIC: [u8; 4] = [0xdb, 0x30, 0x03, 0x0c];
const MAX_SLV_ID: usize = 8;
const RSC_HDR_SIZE: usize = 16;
const HEADER_SIZE: usize = 8 + RSC_HDR_SIZE * MAX_SLV_ID + 8;
const ENTRY_SIZE: usize = 24;

/// VRM register offsets and PMIC5 LDO HPM mode.
pub const VRM_VOLTAGE: u32 = 0x0;
pub const VRM_ENABLE: u32 = 0x4;
pub const VRM_MODE: u32 = 0x8;
pub const PMIC5_LDO_MODE_HPM: u32 = 7;

const MSGID: u32 = 8 | (1 << 16) | (1 << 8);
const CMD_STATUS_COMPL: u32 = 1 << 16;
const AMC_ENABLE: u32 = 1 << 16;
const AMC_TRIGGER: u32 = 1 << 24;
/// Commands per TCS (`DRV_NCPT`); the alioth RSC reports 16, we use <= 3.
const MAX_CMDS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RpmhError {
    /// cmd-db magic mismatch or a header/entry outside the region.
    CmdDbInvalid,
    /// Resource name not present in cmd-db.
    NotFound,
    /// RSC version this driver has no register table for.
    UnsupportedVersion(u32),
    /// The TCS still had commands enabled (owned by someone else).
    TcsBusy,
    BadRequest,
    /// Commands did not complete within the bound; `status` is CMD_STATUS.
    Timeout {
        status: u32,
    },
}

/// Looks up `name` in a cmd-db image read through `read` (byte offset ->
/// byte, bounds-checked against `size`). Returns the resource address.
pub fn cmd_db_lookup(
    size: usize,
    read: impl FnMut(usize) -> u8,
    name: &str,
) -> Result<u32, RpmhError> {
    cmd_db_entry(size, read, name).map(|e| e.addr)
}

/// One cmd-db entry: resource address and the image offset of its aux data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CmdDbEntry {
    pub addr: u32,
    pub aux_offset: usize,
    pub aux_len: usize,
}

/// [`cmd_db_lookup`] with the location of the entry's auxiliary data.
pub fn cmd_db_entry(
    size: usize,
    mut read: impl FnMut(usize) -> u8,
    name: &str,
) -> Result<CmdDbEntry, RpmhError> {
    if size < HEADER_SIZE || name.is_empty() || name.len() > 8 {
        return Err(if size < HEADER_SIZE {
            RpmhError::CmdDbInvalid
        } else {
            RpmhError::BadRequest
        });
    }
    if (0..4).any(|i| read(4 + i) != CMD_DB_MAGIC[i]) {
        return Err(RpmhError::CmdDbInvalid);
    }
    let mut query = [0u8; 8];
    query[..name.len()].copy_from_slice(name.as_bytes());
    let mut rd16 = |off: usize| u16::from_le_bytes([read(off), read(off + 1)]);
    let mut slaves = [(0usize, 0usize, 0usize); MAX_SLV_ID];
    let mut n_slaves = 0;
    for slot in slaves.iter_mut() {
        let hdr = 8 + n_slaves * RSC_HDR_SIZE;
        if rd16(hdr) == 0 {
            break;
        }
        *slot = (
            rd16(hdr + 2) as usize,
            rd16(hdr + 4) as usize,
            rd16(hdr + 6) as usize,
        );
        n_slaves += 1;
    }
    for &(header_offset, data_offset, count) in &slaves[..n_slaves] {
        for entry in 0..count {
            let ent = HEADER_SIZE + header_offset + entry * ENTRY_SIZE;
            if ent + ENTRY_SIZE > size {
                return Err(RpmhError::CmdDbInvalid);
            }
            if (0..8).all(|i| read(ent + i) == query[i]) {
                let a = ent + 16;
                let addr = u32::from_le_bytes([read(a), read(a + 1), read(a + 2), read(a + 3)]);
                let aux_len = u16::from_le_bytes([read(ent + 20), read(ent + 21)]) as usize;
                let offset = u16::from_le_bytes([read(ent + 22), read(ent + 23)]) as usize;
                return Ok(CmdDbEntry {
                    addr,
                    aux_offset: HEADER_SIZE + data_offset + offset,
                    aux_len,
                });
            }
        }
    }
    Err(RpmhError::NotFound)
}

/// Most levels one ARC resource has.
pub const MAX_LEVELS: usize = 16;

/// An ARC (power rail) resource: its address and its rising levels. The index
/// of a level is what a vote carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArcLevels {
    pub addr: u32,
    levels: [u16; MAX_LEVELS],
    count: usize,
}

impl ArcLevels {
    pub fn levels(&self) -> &[u16] {
        &self.levels[..self.count]
    }
}

/// Looks up an ARC resource (`"gfx.lvl"`, `"cx.lvl"`, `"mx.lvl"`). Its aux
/// data is a list of 16-bit levels, starting at 0 (off) and padded with 0.
pub fn cmd_db_levels(
    size: usize,
    mut read: impl FnMut(usize) -> u8,
    name: &str,
) -> Result<ArcLevels, RpmhError> {
    let e = cmd_db_entry(size, &mut read, name)?;
    if e.addr == 0
        || e.aux_len < 4
        || e.aux_len % 2 != 0
        || e.aux_len > 2 * MAX_LEVELS
        || e.aux_offset + e.aux_len > size
    {
        return Err(RpmhError::CmdDbInvalid);
    }
    let mut out = ArcLevels {
        addr: e.addr,
        levels: [0; MAX_LEVELS],
        count: e.aux_len / 2,
    };
    for i in 0..out.count {
        let at = e.aux_offset + 2 * i;
        out.levels[i] = u16::from_le_bytes([read(at), read(at + 1)]);
    }
    let used = &out.levels[..out.count];
    let last = used
        .iter()
        .rposition(|&l| l != 0)
        .ok_or(RpmhError::CmdDbInvalid)?;
    if used[0] != 0 || !used[..=last].is_sorted_by(|a, b| a < b) {
        return Err(RpmhError::CmdDbInvalid);
    }
    out.count = last + 1;
    Ok(out)
}

/// Register layout of one RSC hardware version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RscLayout {
    pub tcs_stride: usize,
    pub cmd_stride: usize,
    pub irq_clear: usize,
    pub control: usize,
    pub cmd_enable: usize,
    pub msgid: usize,
    pub addr: usize,
    pub data: usize,
    pub cmd_status: usize,
}

impl RscLayout {
    pub const V2: Self = Self {
        tcs_stride: 672,
        cmd_stride: 20,
        irq_clear: 0x08,
        control: 0x14,
        cmd_enable: 0x1c,
        msgid: 0x30,
        addr: 0x34,
        data: 0x38,
        cmd_status: 0x3c,
    };
    pub const V3: Self = Self {
        tcs_stride: 672,
        cmd_stride: 24,
        irq_clear: 0x08,
        control: 0x24,
        cmd_enable: 0x2c,
        msgid: 0x34,
        addr: 0x38,
        data: 0x3c,
        cmd_status: 0x40,
    };

    /// Layout for the DRV version word at `drv_base + 0`.
    pub const fn for_version(id: u32) -> Result<Self, RpmhError> {
        match (id >> 16) & 0xff {
            2 => Ok(Self::V2),
            3 => Ok(Self::V3),
            _ => Err(RpmhError::UnsupportedVersion(id)),
        }
    }
}

/// Sends `cmds` (resource address, data) as one active-only request on TCS
/// `tcs` and waits, bounded by `poll_limit` passes, for every command to
/// report completion. `read`/`write` take offsets from the TCS base
/// (`drv_base + tcs_offset`). Pure register sequence, host-testable.
pub fn send_active(
    layout: RscLayout,
    tcs: usize,
    cmds: &[(u32, u32)],
    mut read: impl FnMut(usize) -> u32,
    mut write: impl FnMut(usize, u32),
    poll_limit: u32,
) -> Result<(), RpmhError> {
    if cmds.is_empty() || cmds.len() > MAX_CMDS {
        return Err(RpmhError::BadRequest);
    }
    let t = layout.tcs_stride * tcs;
    if read(t + layout.cmd_enable) != 0 {
        return Err(RpmhError::TcsBusy);
    }
    let cmd = |n: usize, reg: usize| t + reg + layout.cmd_stride * n;
    let mut enable = 0u32;
    for (n, &(addr, data)) in cmds.iter().enumerate() {
        write(cmd(n, layout.msgid), MSGID);
        write(cmd(n, layout.addr), addr);
        write(cmd(n, layout.data), data);
        enable |= 1 << n;
    }
    write(t + layout.cmd_enable, enable);
    // Trigger: clear trigger, clear enable, enable AMC, enable|trigger.
    let ctl = read(t + layout.control) & !AMC_TRIGGER;
    write(t + layout.control, ctl);
    write(t + layout.control, ctl & !AMC_ENABLE);
    write(t + layout.control, AMC_ENABLE);
    write(t + layout.control, AMC_ENABLE | AMC_TRIGGER);
    let mut result = Err(RpmhError::Timeout { status: 0 });
    for _ in 0..poll_limit {
        let mut all = true;
        let mut last = 0;
        for n in 0..cmds.len() {
            last = read(cmd(n, layout.cmd_status));
            if last & CMD_STATUS_COMPL == 0 {
                all = false;
                break;
            }
        }
        if all {
            result = Ok(());
            break;
        }
        result = Err(RpmhError::Timeout { status: last });
        core::hint::spin_loop();
    }
    // Release the TCS either way: disable commands, stop AMC, clear its IRQ.
    write(t + layout.cmd_enable, 0);
    write(t + layout.control, 0);
    write(layout.irq_clear, 1 << tcs);
    result
}

/// The three VRM writes that turn a PMIC5 LDO on at `millivolts` in HPM.
pub const fn ldo_on_cmds(resource: u32, millivolts: u32) -> [(u32, u32); 3] {
    [
        (resource + VRM_VOLTAGE, millivolts),
        (resource + VRM_MODE, PMIC5_LDO_MODE_HPM),
        (resource + VRM_ENABLE, 1),
    ]
}

/// A Bus Clock Manager resource from cmd-db.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bcm {
    pub addr: u32,
    pub unit: u32,
    pub width: u16,
    pub vcd: u8,
}

/// Looks up a BCM (`"MC0"`, `"SH0"`, ...) with its aux data.
pub fn cmd_db_bcm(
    size: usize,
    mut read: impl FnMut(usize) -> u8,
    name: &str,
) -> Result<Bcm, RpmhError> {
    let e = cmd_db_entry(size, &mut read, name)?;
    if e.aux_len < 8 || e.aux_offset + 8 > size {
        return Err(RpmhError::CmdDbInvalid);
    }
    let mut b = [0u8; 8];
    for (i, b) in b.iter_mut().enumerate() {
        *b = read(e.aux_offset + i);
    }
    let bcm = Bcm {
        addr: e.addr,
        unit: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        width: u16::from_le_bytes([b[4], b[5]]),
        vcd: b[6],
    };
    if bcm.addr == 0 {
        return Err(RpmhError::CmdDbInvalid);
    }
    Ok(bcm)
}

const BCM_COMMIT: u32 = 1 << 30;
const BCM_VALID: u32 = 1 << 29;
const BCM_VOTE_MAX: u64 = 0x3fff;

impl Bcm {
    /// Peak vote for a bus clock of `hz` (`bytes/s / buswidth`), at least 1
    /// and capped to the 14-bit field. Mask-type BCMs (ACV) carry no usable
    /// unit/width and are refused here.
    pub fn peak_vote(&self, hz: u64) -> Result<u32, RpmhError> {
        if self.unit == 0 || self.width == 0 {
            return Err(RpmhError::CmdDbInvalid);
        }
        Ok((hz * self.width as u64 / self.unit as u64).clamp(1, BCM_VOTE_MAX) as u32)
    }
}

/// Orders `(bcm, vote_y)` by VCD and encodes one active-only command each,
/// committing only on the last command of every VCD.
pub fn bcm_peak_cmds<const N: usize>(mut votes: [(Bcm, u32); N]) -> [(u32, u32); N] {
    votes.sort_unstable_by_key(|(b, _)| b.vcd);
    core::array::from_fn(|i| {
        let (bcm, vote) = votes[i];
        let last = i + 1 == N || votes[i + 1].0.vcd != bcm.vcd;
        let commit = if last { BCM_COMMIT } else { 0 };
        (bcm.addr, commit | BCM_VALID | (vote & BCM_VOTE_MAX as u32))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::vec;
    use std::vec::Vec;

    fn cmd_db_image(entries: &[(&str, u32)]) -> Vec<u8> {
        let mut img = vec![0u8; HEADER_SIZE + 64 + entries.len() * ENTRY_SIZE];
        img[4..8].copy_from_slice(&CMD_DB_MAGIC);
        // slave 0: ARC-ish placeholder with zero entries, slave 1: VRM.
        img[8..10].copy_from_slice(&3u16.to_le_bytes());
        let vrm = 8 + RSC_HDR_SIZE;
        img[vrm..vrm + 2].copy_from_slice(&4u16.to_le_bytes());
        img[vrm + 2..vrm + 4].copy_from_slice(&64u16.to_le_bytes());
        img[vrm + 6..vrm + 8].copy_from_slice(&(entries.len() as u16).to_le_bytes());
        for (i, (name, addr)) in entries.iter().enumerate() {
            let e = HEADER_SIZE + 64 + i * ENTRY_SIZE;
            img[e..e + name.len()].copy_from_slice(name.as_bytes());
            img[e + 16..e + 20].copy_from_slice(&addr.to_le_bytes());
        }
        img
    }

    #[test]
    fn cmd_db_finds_ldo_addresses() {
        let img = cmd_db_image(&[("ldoc1", 0x40300), ("ldoc10", 0x40c00)]);
        let read = |o: usize| img[o];
        assert_eq!(cmd_db_lookup(img.len(), read, "ldoc10"), Ok(0x40c00));
        assert_eq!(cmd_db_lookup(img.len(), |o| img[o], "ldoc1"), Ok(0x40300));
        assert_eq!(
            cmd_db_lookup(img.len(), |o| img[o], "ldoc2"),
            Err(RpmhError::NotFound)
        );
        // "ldoc1" must not match "ldoc10" (full 8-byte compare).
        let only10 = cmd_db_image(&[("ldoc10", 0x40c00)]);
        assert_eq!(
            cmd_db_lookup(only10.len(), |o| only10[o], "ldoc1"),
            Err(RpmhError::NotFound)
        );
    }

    #[test]
    fn cmd_db_levels_are_read_and_checked() {
        // One entry whose aux data follows the entry table.
        let build = |levels: &[u16]| {
            let mut img = cmd_db_image(&[("cx.lvl", 0x30000)]);
            let entry = HEADER_SIZE + 64;
            let e = cmd_db_entry(img.len(), |o| img[o], "cx.lvl").unwrap();
            let at = img.len().next_multiple_of(4);
            img.resize(at, 0);
            let base =
                e.aux_offset - u16::from_le_bytes([img[entry + 22], img[entry + 23]]) as usize;
            img[entry + 20..entry + 22].copy_from_slice(&(levels.len() as u16 * 2).to_le_bytes());
            img[entry + 22..entry + 24].copy_from_slice(&((at - base) as u16).to_le_bytes());
            img.extend(levels.iter().flat_map(|l| l.to_le_bytes()));
            img
        };
        let get = |levels: &[u16]| {
            let img = build(levels);
            cmd_db_levels(img.len(), |o| img[o], "cx.lvl")
        };
        let l = get(&[0, 48, 64, 128, 0, 0]).unwrap();
        assert_eq!((l.addr, l.levels()), (0x30000, &[0, 48, 64, 128][..]));
        for bad in [
            &[0, 0, 0][..],
            &[16, 48],
            &[0, 64, 48],
            &[0, 48, 0, 64],
            &[0],
            &[0; 17],
        ] {
            assert_eq!(get(bad), Err(RpmhError::CmdDbInvalid), "{bad:?}");
        }
        let img = build(&[0, 48, 64]);
        assert_eq!(
            cmd_db_levels(img.len() - 1, |o| img[o], "cx.lvl"),
            Err(RpmhError::CmdDbInvalid)
        );
    }

    #[test]
    fn cmd_db_rejects_bad_magic_and_out_of_range_entries() {
        let mut img = cmd_db_image(&[("ldoc1", 1)]);
        img[4] = 0;
        assert_eq!(
            cmd_db_lookup(img.len(), |o| img[o], "ldoc1"),
            Err(RpmhError::CmdDbInvalid)
        );
        let img = cmd_db_image(&[("ldoc1", 1)]);
        let short = img.len() - 1;
        assert_eq!(
            cmd_db_lookup(short, |o| img[o], "ldoc1"),
            Err(RpmhError::CmdDbInvalid)
        );
        assert_eq!(
            cmd_db_lookup(8, |_| 0, "ldoc1"),
            Err(RpmhError::CmdDbInvalid)
        );
    }

    #[test]
    fn bcm_aux_data_votes_and_commit_per_vcd() {
        let mut img = cmd_db_image(&[("MC0", 0x50000), ("SH0", 0x50004)]);
        let aux = img.len() - HEADER_SIZE;
        let vrm = 8 + RSC_HDR_SIZE;
        img[vrm + 4..vrm + 6].copy_from_slice(&(aux as u16).to_le_bytes());
        for (i, vcd) in [(0usize, 0u8), (1, 1)] {
            let e = HEADER_SIZE + 64 + i * ENTRY_SIZE;
            img[e + 20..e + 22].copy_from_slice(&8u16.to_le_bytes());
            img[e + 22..e + 24].copy_from_slice(&(8 * i as u16).to_le_bytes());
            img.extend_from_slice(&1_000_000u32.to_le_bytes());
            img.extend_from_slice(&4u16.to_le_bytes());
            img.extend_from_slice(&[vcd, 0]);
        }
        let get = |n: &str| cmd_db_bcm(img.len(), |o| img[o], n).unwrap();
        let (mc0, sh0) = (get("MC0"), get("SH0"));
        assert_eq!(
            (mc0.addr, mc0.unit, mc0.width, mc0.vcd),
            (0x50000, 1_000_000, 4, 0)
        );
        assert_eq!(mc0.peak_vote(1_804_000_000), Ok(7216));
        assert_eq!(mc0.peak_vote(0), Ok(1));
        assert!(Bcm { unit: 0, ..mc0 }.peak_vote(1).is_err());
        assert_eq!(mc0.peak_vote(u32::MAX as u64 * 100), Ok(0x3fff));
        // Same VCD: only the last commits; another VCD commits on its own.
        let same = Bcm {
            addr: 0x50008,
            ..mc0
        };
        assert_eq!(
            bcm_peak_cmds([(sh0, 7), (mc0, 5), (same, 6)]),
            [
                (0x50000, BCM_VALID | 5),
                (0x50008, BCM_COMMIT | BCM_VALID | 6),
                (0x50004, BCM_COMMIT | BCM_VALID | 7),
            ]
        );
        // Truncated aux data is refused.
        assert_eq!(
            cmd_db_bcm(img.len() - 1, |o| img[o], "SH0"),
            Err(RpmhError::CmdDbInvalid)
        );
    }

    struct FakeRsc {
        regs: RefCell<BTreeMap<usize, u32>>,
        writes: RefCell<Vec<(usize, u32)>>,
        complete: bool,
    }

    impl FakeRsc {
        fn new(complete: bool) -> Self {
            Self {
                regs: RefCell::new(BTreeMap::new()),
                writes: RefCell::new(Vec::new()),
                complete,
            }
        }
        fn read(&self, off: usize) -> u32 {
            let l = RscLayout::V2;
            let rel = off % l.tcs_stride;
            if self.complete
                && rel >= l.cmd_status
                && (rel - l.cmd_status).is_multiple_of(l.cmd_stride)
            {
                return CMD_STATUS_COMPL;
            }
            *self.regs.borrow().get(&off).unwrap_or(&0)
        }
        fn write(&self, off: usize, v: u32) {
            self.writes.borrow_mut().push((off, v));
            self.regs.borrow_mut().insert(off, v);
        }
    }

    #[test]
    fn active_request_programs_commands_triggers_and_releases() {
        let rsc = FakeRsc::new(true);
        let cmds = ldo_on_cmds(0x40c00, 3000);
        let r = send_active(
            RscLayout::V2,
            0,
            &cmds,
            |o| rsc.read(o),
            |o, v| rsc.write(o, v),
            10,
        );
        assert_eq!(r, Ok(()));
        let w = rsc.writes.borrow();
        let l = RscLayout::V2;
        assert!(w.contains(&(l.msgid, MSGID)));
        assert!(w.contains(&(l.addr, 0x40c00)));
        assert!(w.contains(&(l.data, 3000)));
        assert!(w.contains(&(l.addr + l.cmd_stride, 0x40c08)));
        assert!(w.contains(&(l.data + l.cmd_stride, PMIC5_LDO_MODE_HPM)));
        assert!(w.contains(&(l.addr + 2 * l.cmd_stride, 0x40c04)));
        assert!(w.contains(&(l.data + 2 * l.cmd_stride, 1)));
        assert!(w.contains(&(l.cmd_enable, 0b111)));
        assert!(w.contains(&(l.control, AMC_ENABLE | AMC_TRIGGER)));
        // Released afterwards.
        assert_eq!(
            w[w.len() - 3..],
            [(l.cmd_enable, 0), (l.control, 0), (l.irq_clear, 1)]
        );
    }

    #[test]
    fn timeout_still_releases_and_busy_tcs_is_refused() {
        let rsc = FakeRsc::new(false);
        let r = send_active(
            RscLayout::V2,
            1,
            &ldo_on_cmds(0x40300, 1800),
            |o| rsc.read(o),
            |o, v| rsc.write(o, v),
            5,
        );
        assert!(matches!(r, Err(RpmhError::Timeout { .. })));
        let l = RscLayout::V2;
        let w = rsc.writes.borrow();
        assert_eq!(w.last(), Some(&(l.irq_clear, 1 << 1)));
        drop(w);
        let busy = FakeRsc::new(true);
        busy.write(l.cmd_enable, 1);
        assert_eq!(
            send_active(
                l,
                0,
                &[(1, 1)],
                |o| busy.read(o),
                |o, v| busy.write(o, v),
                5
            ),
            Err(RpmhError::TcsBusy)
        );
    }

    #[test]
    fn version_selects_layout() {
        assert_eq!(RscLayout::for_version(0x0002_0700), Ok(RscLayout::V2));
        assert_eq!(RscLayout::for_version(0x0003_0000), Ok(RscLayout::V3));
        assert_eq!(
            RscLayout::for_version(0x0001_0000),
            Err(RpmhError::UnsupportedVersion(0x0001_0000))
        );
    }
}
