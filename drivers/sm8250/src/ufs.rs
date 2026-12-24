//! Read-only UFS SCSI commands on a host controller that firmware (ABL) left
//! running (`bmllm.ufs=gpt`, owner-approved).
//!
//! The controller is **not** initialised here: HCE, the link, the request
//! list base and run/stop are taken exactly as ABL left them (observed on the
//! phone 2026-12-16: `HCE=1`, `UTRLRSR=1`, `UTRLDBR=0`). The driver uses one
//! transfer-request slot of ABL's list, refuses to start if any slot is busy,
//! issues only READ CAPACITY(10) and READ(10), never enables crypto or
//! interrupts, and has no write command at all.
//!
//! Register offsets, descriptor and UPIU layouts are JEDEC UFSHCI / UFS facts
//! (cross-checked against Linux `include/ufs/ufshci.h` and `ufs.h`, read as
//! documentation only; no code copied):
//!
//! * UTRD (32 bytes): DW0 command type [31:28] (1 = UFS storage), data
//!   direction [26:25] (2 = device to host), interrupt bit 24, crypto bit 23;
//!   DW2 byte 0 = OCS (set to 0x0F before submit, 0 = success); DW4-5 UCD
//!   base (128-byte aligned); DW6 response UPIU length [15:0] and offset
//!   [31:16]; DW7 PRDT length [15:0] (entries) and offset [31:16]; offsets
//!   and lengths in dwords.
//! * UCD: command UPIU at 0, response UPIU at 512, PRDT at 1024.
//! * PRDT entry (16 bytes): address (DW0-1), byte count - 1 (DW3).
//! * Command UPIU: transaction 0x01, flags (0x40 = read), LUN, task tag,
//!   command set 0 (SCSI), expected transfer length (big-endian) at 12, CDB at
//!   16. Response UPIU: transaction 0x21, response byte 6, SCSI status byte
//!   7; sense data length (big-endian) at 32, sense data at 34.
//! * UTRLCLR: writing 0 to a slot's bit aborts it (1 = no change).

const UTRLBA: usize = 0x50;
const UTRLBAU: usize = 0x54;
const UTRLDBR: usize = 0x58;
const UTRLCLR: usize = 0x5c;
const UTRLRSR: usize = 0x60;
const HCE: usize = 0x34;
const IS: usize = 0x20;
const IS_UTRCS: u32 = 1 << 0;

const UTRD_SIZE: usize = 32;
const RESP_OFFSET: usize = 512;
const PRDT_OFFSET: usize = 1024;
/// Bytes of command-descriptor memory the caller provides (one PRDT entry).
pub const UCD_SIZE: usize = PRDT_OFFSET + 16;
/// Largest single transfer (one PRDT entry).
pub const MAX_TRANSFER: usize = 256 * 1024;
const OCS_INVALID: u8 = 0x0f;
const SLOT: usize = 0;

const UPIU_COMMAND: u8 = 0x01;
const UPIU_RESPONSE: u8 = 0x21;
const FLAG_READ: u8 = 0x40;
const SCSI_READ_CAPACITY_10: u8 = 0x25;
const SCSI_READ_10: u8 = 0x28;
const SCSI_CHECK_CONDITION: u8 = 0x02;

/// Controller access: MMIO, cache maintenance for DMA, and a delay.
///
/// Addresses are physical; the apps SMMU contexts for the UFS stream IDs
/// were observed with translation disabled (identity), so CPU physical ==
/// device address.
pub trait UfsHw {
    fn read32(&mut self, off: usize) -> u32;
    fn write32(&mut self, off: usize, value: u32);
    /// Clean and invalidate `[addr, addr+len)` from the data caches.
    fn dma_sync(&mut self, addr: usize, len: usize);
    fn delay_us(&mut self, us: u32);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UfsError {
    /// Controller not enabled or the request list not running.
    NotRunning,
    /// A transfer-request slot was already in use (firmware left work).
    Busy(u32),
    /// Buffer not 64-byte aligned, empty, or larger than [`MAX_TRANSFER`].
    BadBuffer,
    /// Request did not complete; it was aborted through UTRLCLR.
    Timeout,
    /// Overall command status from the UTRD.
    Ocs(u8),
    /// Response UPIU malformed.
    BadResponse,
    /// SCSI status (sense key when CHECK CONDITION).
    Scsi { status: u8, sense_key: u8 },
}

/// Logical-unit geometry from READ CAPACITY(10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capacity {
    pub block_size: u32,
    pub block_count: u64,
}

/// Read-only command issuer over a running controller.
pub struct Ufs<H: UfsHw> {
    hw: H,
    utrd: usize,
    ucd: usize,
    tag: u8,
    poll_limit: u32,
}

impl<H: UfsHw> core::fmt::Debug for Ufs<H> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Ufs")
            .field("utrd", &self.utrd)
            .field("ucd", &self.ucd)
            .finish()
    }
}

/// Physical base of the transfer-request list ABL programmed. Read-only.
pub fn request_list_base<H: UfsHw>(hw: &mut H) -> u64 {
    (u64::from(hw.read32(UTRLBAU)) << 32) | u64::from(hw.read32(UTRLBA))
}

impl<H: UfsHw> Ufs<H> {
    /// Attaches to a running controller.
    ///
    /// # Safety
    ///
    /// `ucd` must point to [`UCD_SIZE`] bytes of memory, 128-byte aligned,
    /// owned exclusively by this driver for its lifetime; the request list
    /// that `UTRLBA` names must be mapped and not used by anything else.
    pub unsafe fn attach(mut hw: H, ucd: usize, poll_limit: u32) -> Result<Self, UfsError> {
        if hw.read32(HCE) & 1 == 0 || hw.read32(UTRLRSR) & 1 == 0 {
            return Err(UfsError::NotRunning);
        }
        let busy = hw.read32(UTRLDBR);
        if busy != 0 {
            return Err(UfsError::Busy(busy));
        }
        if !ucd.is_multiple_of(128) {
            return Err(UfsError::BadBuffer);
        }
        let base = request_list_base(&mut hw);
        if base == 0 || !base.is_multiple_of(1024) || base > usize::MAX as u64 {
            return Err(UfsError::NotRunning);
        }
        Ok(Self {
            utrd: base as usize + SLOT * UTRD_SIZE,
            hw,
            ucd,
            tag: 0,
            poll_limit,
        })
    }

    /// READ CAPACITY(10). Retries once on CHECK CONDITION (a unit attention
    /// is normal after the link was handed over).
    pub fn read_capacity(&mut self, lun: u8, buf: &mut [u8]) -> Result<Capacity, UfsError> {
        if buf.len() < 64 {
            return Err(UfsError::BadBuffer);
        }
        let cdb = [SCSI_READ_CAPACITY_10, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut last = Err(UfsError::BadResponse);
        for _ in 0..3 {
            last = self.command(lun, &cdb, &mut buf[..64], 8);
            match last {
                Err(UfsError::Scsi {
                    status: SCSI_CHECK_CONDITION,
                    ..
                }) => continue,
                _ => break,
            }
        }
        last?;
        let last_lba = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
        let block_size = u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]);
        Ok(Capacity {
            block_size,
            block_count: u64::from(last_lba) + 1,
        })
    }

    /// READ(10) of `buf.len() / block_size` blocks at `lba` into `buf`
    /// (64-byte aligned, at most [`MAX_TRANSFER`]).
    pub fn read10(
        &mut self,
        lun: u8,
        lba: u32,
        block_size: u32,
        buf: &mut [u8],
    ) -> Result<(), UfsError> {
        if block_size == 0 || !buf.len().is_multiple_of(block_size as usize) {
            return Err(UfsError::BadBuffer);
        }
        let blocks = buf.len() / block_size as usize;
        if blocks == 0 || blocks > u16::MAX as usize {
            return Err(UfsError::BadBuffer);
        }
        let l = lba.to_be_bytes();
        let n = (blocks as u16).to_be_bytes();
        let cdb = [SCSI_READ_10, 0, l[0], l[1], l[2], l[3], 0, n[0], n[1], 0];
        let len = buf.len();
        self.command(lun, &cdb, buf, len)
    }

    fn command(
        &mut self,
        lun: u8,
        cdb: &[u8],
        buf: &mut [u8],
        expected: usize,
    ) -> Result<(), UfsError> {
        let addr = buf.as_mut_ptr() as usize;
        if buf.is_empty()
            || buf.len() > MAX_TRANSFER
            || !addr.is_multiple_of(64)
            || expected > buf.len()
        {
            return Err(UfsError::BadBuffer);
        }
        if self.hw.read32(UTRLDBR) & (1 << SLOT) != 0 {
            return Err(UfsError::Busy(self.hw.read32(UTRLDBR)));
        }
        self.tag = self.tag.wrapping_add(1) & 0x1f;
        let tag = self.tag;

        // SAFETY: `attach` contract: UCD_SIZE bytes owned by us; the UTRD
        // slot is in the firmware list that the caller excluded from use.
        let ucd = unsafe { core::slice::from_raw_parts_mut(self.ucd as *mut u8, UCD_SIZE) };
        ucd.fill(0);
        let cmd = &mut ucd[..32];
        cmd[0] = UPIU_COMMAND;
        cmd[1] = FLAG_READ;
        cmd[2] = lun;
        cmd[3] = tag;
        cmd[12..16].copy_from_slice(&(expected as u32).to_be_bytes());
        cmd[16..16 + cdb.len()].copy_from_slice(cdb);
        let prd = &mut ucd[PRDT_OFFSET..PRDT_OFFSET + 16];
        prd[0..8].copy_from_slice(&(addr as u64).to_le_bytes());
        prd[12..16].copy_from_slice(&((expected as u32 - 1) & 0x3_ffff).to_le_bytes());

        // SAFETY: as above.
        let utrd = unsafe { core::slice::from_raw_parts_mut(self.utrd as *mut u8, UTRD_SIZE) };
        utrd.fill(0);
        let dw0: u32 = (1 << 28) | (2 << 25);
        utrd[0..4].copy_from_slice(&dw0.to_le_bytes());
        utrd[8] = OCS_INVALID;
        utrd[16..24].copy_from_slice(&(self.ucd as u64).to_le_bytes());
        let dw6 = ((RESP_OFFSET as u32 >> 2) << 16) | (512 >> 2);
        utrd[24..28].copy_from_slice(&dw6.to_le_bytes());
        let dw7 = ((PRDT_OFFSET as u32 >> 2) << 16) | 1;
        utrd[28..32].copy_from_slice(&dw7.to_le_bytes());

        self.hw.dma_sync(self.utrd, UTRD_SIZE);
        self.hw.dma_sync(self.ucd, UCD_SIZE);
        self.hw.dma_sync(addr, buf.len());
        self.hw.write32(IS, IS_UTRCS);
        self.hw.write32(UTRLDBR, 1 << SLOT);

        let mut done = false;
        for _ in 0..self.poll_limit {
            if self.hw.read32(UTRLDBR) & (1 << SLOT) == 0 {
                done = true;
                break;
            }
            self.hw.delay_us(10);
        }
        if !done {
            self.hw.write32(UTRLCLR, !(1u32 << SLOT));
            for _ in 0..self.poll_limit {
                if self.hw.read32(UTRLDBR) & (1 << SLOT) == 0 {
                    break;
                }
                self.hw.delay_us(10);
            }
            return Err(UfsError::Timeout);
        }
        self.hw.write32(IS, IS_UTRCS);
        self.hw.dma_sync(self.utrd, UTRD_SIZE);
        self.hw.dma_sync(self.ucd, UCD_SIZE);
        self.hw.dma_sync(addr, buf.len());

        // SAFETY: as above; re-borrow after the device wrote them.
        let utrd = unsafe { core::slice::from_raw_parts(self.utrd as *const u8, UTRD_SIZE) };
        let ocs = utrd[8];
        if ocs != 0 {
            return Err(UfsError::Ocs(ocs));
        }
        // SAFETY: as above.
        let ucd = unsafe { core::slice::from_raw_parts(self.ucd as *const u8, UCD_SIZE) };
        let resp = &ucd[RESP_OFFSET..RESP_OFFSET + 64];
        if resp[0] & 0x3f != UPIU_RESPONSE & 0x3f || resp[3] != tag {
            return Err(UfsError::BadResponse);
        }
        let status = resp[7];
        if resp[6] != 0 || status != 0 {
            let sense_len = u16::from_be_bytes([resp[32], resp[33]]) as usize;
            let sense_key = if sense_len >= 3 {
                resp[34 + 2] & 0x0f
            } else {
                0
            };
            return Err(UfsError::Scsi { status, sense_key });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::boxed::Box;
    use std::vec;
    use std::vec::Vec;

    /// Simulated controller: on a doorbell write it decodes the UTRD/UCD
    /// from memory and answers READ CAPACITY / READ(10) from `disk`.
    struct Sim {
        regs: [u32; 64],
        utrl: Vec<u8>,
        disk: Vec<u8>,
        block: u32,
        unit_attention: u32,
        hang: bool,
        cleared: bool,
        syncs: usize,
    }

    #[repr(C, align(1024))]
    struct Aligned([u8; 4096]);

    impl Sim {
        fn new(disk: Vec<u8>, block: u32) -> Box<Self> {
            let mut s = Box::new(Self {
                regs: [0; 64],
                utrl: vec![0; 2048],
                disk,
                block,
                unit_attention: 0,
                hang: false,
                cleared: false,
                syncs: 0,
            });
            let base = s.utrl.as_ptr() as usize;
            let aligned = (base + 1023) & !1023;
            s.regs[HCE / 4] = 1;
            s.regs[UTRLRSR / 4] = 1;
            s.regs[UTRLBA / 4] = aligned as u32;
            s.regs[UTRLBAU / 4] = (aligned as u64 >> 32) as u32;
            s
        }

        fn execute(&mut self) {
            let base = request_list_base(self) as usize;
            // SAFETY: test buffers outlive the simulated controller and are aligned.
            let utrd = unsafe { core::slice::from_raw_parts_mut(base as *mut u8, 32) };
            assert_eq!(
                u32::from_le_bytes(utrd[0..4].try_into().unwrap()),
                0x1400_0000
            );
            assert_eq!(utrd[8], OCS_INVALID);
            let ucd = u64::from_le_bytes(utrd[16..24].try_into().unwrap()) as usize;
            // SAFETY: test buffers outlive the simulated controller and are aligned.
            let ucd = unsafe { core::slice::from_raw_parts_mut(ucd as *mut u8, UCD_SIZE) };
            assert_eq!(ucd[0], UPIU_COMMAND);
            let tag = ucd[3];
            let lun = ucd[2];
            let expected = u32::from_be_bytes(ucd[12..16].try_into().unwrap()) as usize;
            let cdb: Vec<u8> = ucd[16..32].to_vec();
            let data = u64::from_le_bytes(ucd[1024..1032].try_into().unwrap()) as usize;
            let count = (u32::from_le_bytes(ucd[1036..1040].try_into().unwrap()) + 1) as usize;
            assert_eq!(count, expected);
            // SAFETY: test buffers outlive the simulated controller and are aligned.
            let out = unsafe { core::slice::from_raw_parts_mut(data as *mut u8, count) };
            let resp = &mut ucd[512..576];
            resp[0] = UPIU_RESPONSE;
            resp[3] = tag;
            if lun != 0 {
                utrd[8] = 0x01; // invalid command table attributes
                return;
            }
            if self.unit_attention > 0 {
                self.unit_attention -= 1;
                resp[7] = SCSI_CHECK_CONDITION;
                resp[32..34].copy_from_slice(&18u16.to_be_bytes());
                resp[36] = 0x06;
                utrd[8] = 0;
                return;
            }
            match cdb[0] {
                SCSI_READ_CAPACITY_10 => {
                    let last = (self.disk.len() as u32 / self.block) - 1;
                    out[0..4].copy_from_slice(&last.to_be_bytes());
                    out[4..8].copy_from_slice(&self.block.to_be_bytes());
                }
                SCSI_READ_10 => {
                    let lba = u32::from_be_bytes(cdb[2..6].try_into().unwrap()) as usize;
                    let n = u16::from_be_bytes([cdb[7], cdb[8]]) as usize;
                    let b = self.block as usize;
                    out.copy_from_slice(&self.disk[lba * b..(lba + n) * b]);
                }
                _ => panic!("unexpected command {:#x}", cdb[0]),
            }
            utrd[8] = 0;
        }
    }

    impl UfsHw for Box<Sim> {
        fn read32(&mut self, off: usize) -> u32 {
            (**self).read32(off)
        }
        fn write32(&mut self, off: usize, value: u32) {
            (**self).write32(off, value)
        }
        fn dma_sync(&mut self, _addr: usize, _len: usize) {
            self.syncs += 1;
        }
        fn delay_us(&mut self, _us: u32) {}
    }

    impl UfsHw for Sim {
        fn read32(&mut self, off: usize) -> u32 {
            self.regs[off / 4]
        }
        fn write32(&mut self, off: usize, value: u32) {
            match off {
                UTRLDBR => {
                    assert_eq!(value, 1, "only slot 0 is used");
                    if self.hang {
                        self.regs[UTRLDBR / 4] = value;
                    } else {
                        self.execute();
                    }
                }
                UTRLCLR => {
                    assert_eq!(value, !1u32);
                    self.cleared = true;
                    self.regs[UTRLDBR / 4] = 0;
                }
                IS => {}
                _ => panic!("unexpected register write {off:#x}"),
            }
        }
        fn dma_sync(&mut self, _addr: usize, _len: usize) {}
        fn delay_us(&mut self, _us: u32) {}
    }

    fn disk(blocks: usize, bs: usize) -> Vec<u8> {
        (0..blocks * bs)
            .map(|i| (i / bs) as u8 ^ (i as u8))
            .collect()
    }

    #[test]
    fn capacity_then_reads_match_the_disk() {
        let d = disk(16, 4096);
        let sim = Sim::new(d.clone(), 4096);
        let mut ucd = Box::new(Aligned([0; 4096]));
        let mut buf = Box::new(Aligned([0; 4096]));
        // SAFETY: test buffers outlive the simulated controller and are aligned.
        let mut ufs = unsafe { Ufs::attach(sim, ucd.0.as_mut_ptr() as usize, 100) }.unwrap();
        let cap = ufs.read_capacity(0, &mut buf.0).unwrap();
        assert_eq!(
            cap,
            Capacity {
                block_size: 4096,
                block_count: 16
            }
        );
        ufs.read10(0, 5, 4096, &mut buf.0).unwrap();
        assert_eq!(&buf.0[..], &d[5 * 4096..6 * 4096]);
        assert!(ufs.hw.syncs >= 12, "caches maintained around every command");
    }

    /// One PRDT entry holds up to 256 KiB, and no more is asked for.
    #[test]
    fn the_largest_transfer_is_one_entry_of_256_kib() {
        #[repr(C, align(4096))]
        struct Big([u8; MAX_TRANSFER + 4096]);
        let d = disk(65, 4096);
        let sim = Sim::new(d.clone(), 4096);
        let mut ucd = Box::new(Aligned([0; 4096]));
        let mut buf = Box::new(Big([0; MAX_TRANSFER + 4096]));
        // SAFETY: test buffers outlive the simulated controller and are aligned.
        let mut ufs = unsafe { Ufs::attach(sim, ucd.0.as_mut_ptr() as usize, 100) }.unwrap();
        ufs.read10(0, 1, 4096, &mut buf.0[..MAX_TRANSFER]).unwrap();
        assert_eq!(&buf.0[..MAX_TRANSFER], &d[4096..4096 + MAX_TRANSFER]);
        assert_eq!(
            u32::from_le_bytes(ucd.0[1036..1040].try_into().unwrap()),
            0x3_ffff
        );
        assert_eq!(ufs.read10(0, 0, 4096, &mut buf.0), Err(UfsError::BadBuffer));
    }

    #[test]
    fn unit_attention_is_retried() {
        let mut sim = Sim::new(disk(4, 4096), 4096);
        sim.unit_attention = 1;
        let mut ucd = Box::new(Aligned([0; 4096]));
        let mut buf = Box::new(Aligned([0; 4096]));
        // SAFETY: test buffers outlive the simulated controller and are aligned.
        let mut ufs = unsafe { Ufs::attach(sim, ucd.0.as_mut_ptr() as usize, 100) }.unwrap();
        assert_eq!(ufs.read_capacity(0, &mut buf.0).unwrap().block_count, 4);
    }

    #[test]
    fn errors_are_reported_not_hidden() {
        let sim = Sim::new(disk(4, 4096), 4096);
        let mut ucd = Box::new(Aligned([0; 4096]));
        let mut buf = Box::new(Aligned([0; 4096]));
        // SAFETY: test buffers outlive the simulated controller and are aligned.
        let mut ufs = unsafe { Ufs::attach(sim, ucd.0.as_mut_ptr() as usize, 100) }.unwrap();
        assert_eq!(ufs.read_capacity(7, &mut buf.0), Err(UfsError::Ocs(1)));
        assert_eq!(
            ufs.read10(0, 0, 4096, &mut buf.0[1..4097 - 64]),
            Err(UfsError::BadBuffer)
        );
        ufs.hw.unit_attention = 5;
        assert_eq!(
            ufs.read10(0, 0, 4096, &mut buf.0),
            Err(UfsError::Scsi {
                status: 2,
                sense_key: 6
            })
        );
    }

    #[test]
    fn hung_request_is_aborted_through_utrlclr() {
        let mut sim = Sim::new(disk(4, 4096), 4096);
        sim.hang = true;
        let mut ucd = Box::new(Aligned([0; 4096]));
        let mut buf = Box::new(Aligned([0; 4096]));
        // SAFETY: test buffers outlive the simulated controller and are aligned.
        let mut ufs = unsafe { Ufs::attach(sim, ucd.0.as_mut_ptr() as usize, 10) }.unwrap();
        assert_eq!(ufs.read10(0, 0, 4096, &mut buf.0), Err(UfsError::Timeout));
        assert!(ufs.hw.cleared);
    }

    #[test]
    fn refuses_a_busy_or_stopped_controller() {
        let mut ucd = Box::new(Aligned([0; 4096]));
        let mut sim = Sim::new(disk(4, 4096), 4096);
        sim.regs[UTRLDBR / 4] = 0x4;
        // SAFETY: test buffers outlive the simulated controller and are aligned.
        let r = unsafe { Ufs::attach(sim, ucd.0.as_mut_ptr() as usize, 10) };
        assert_eq!(r.unwrap_err(), UfsError::Busy(4));
        let mut sim = Sim::new(disk(4, 4096), 4096);
        sim.regs[UTRLRSR / 4] = 0;
        // SAFETY: test buffers outlive the simulated controller and are aligned.
        let r = unsafe { Ufs::attach(sim, ucd.0.as_mut_ptr() as usize, 10) };
        assert_eq!(r.unwrap_err(), UfsError::NotRunning);
    }
}
