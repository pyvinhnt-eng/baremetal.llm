//! The firmware parser, HFI queues, SMMU plan, PAS gate and RPMh tables on
//! their own. Input values are made up for the tests.

extern crate std;

use crate::bus::{Block, Bus, Reg, Space};
use crate::gmu_fw::{parse, BlockLayout, FwError, Target, Window, MAX_BLOCKS};
use crate::hfi::{header, Hfi, HfiError, PAD, QUEUE_HEADER, READ_AT, TABLE_HEADER, WRITE_AT};
use crate::pas::{PasCall, PasError, PasGate, Scm, ZapImage};
use crate::smmu::{self, Context, Geometry, SmmuError, SmmuReg};
use std::collections::HashMap;
use std::vec::Vec;

const LAYOUT: BlockLayout = BlockLayout {
    header_words: 4,
    addr_word: 0,
    size_word: 1,
    type_word: 2,
    value_word: 3,
    size_in_bytes: true,
};

fn image(blocks: &[(u32, u32, u32)]) -> Vec<u8> {
    let mut out = Vec::new();
    for &(addr, size, data_words) in blocks {
        for w in [addr, size, 0, 0] {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out.resize(out.len() + data_words as usize * 4, 0x5a);
    }
    out
}

fn check(blocks: &[(u32, u32, u32)], extra: &[Window]) -> Result<usize, FwError> {
    parse(&image(blocks), &LAYOUT, extra).map(|f| f.blocks().count())
}

#[test]
fn firmware_blocks_are_bounds_checked() {
    assert_eq!(check(&[(0, 8, 2), (0x1000_4000, 4, 1)], &[]), Ok(2));
    assert_eq!(check(&[], &[]), Err(FwError::Empty));
    assert_eq!(check(&[(0x4000, 4, 1)], &[]), Err(FwError::NoEntry));
    // Truncated header and data.
    assert_eq!(
        parse(&[0; 15], &LAYOUT, &[]).err(),
        Some(FwError::Truncated)
    );
    assert_eq!(check(&[(0, 8, 1)], &[]), Err(FwError::Truncated));
    assert_eq!(check(&[(0, !3, 1)], &[]), Err(FwError::Truncated));
    // Sizes and alignment.
    assert_eq!(check(&[(0, 0, 0)], &[]), Err(FwError::Size));
    assert_eq!(check(&[(0, 6, 2)], &[]), Err(FwError::Size));
    assert_eq!(check(&[(2, 4, 1)], &[]), Err(FwError::Size));
    let words = BlockLayout {
        size_in_bytes: false,
        ..LAYOUT
    };
    assert_eq!(
        parse(&image(&[(0, u32::MAX, 1)]), &words, &[]).err(),
        Some(FwError::Size)
    );
    // Windows: past the end of ITCM into the icache window is not one block.
    assert_eq!(
        check(&[(0, 0x4004, 0x1001)], &[]),
        Err(FwError::OutOfWindow)
    );
    for addr in [0x1000_8000, 0x0100_0000, 0x6000_1000, 0xffff_fffc] {
        assert_eq!(
            check(&[(0, 4, 1), (addr, 4, 1)], &[]),
            Err(FwError::OutOfWindow),
            "{addr:#x}"
        );
    }
    // A caller's window.
    let dcache = [Window {
        base: 0x2000_0000,
        len: 0x1000,
    }];
    let fw = image(&[(0, 4, 1), (0x2000_0000, 4, 1)]);
    let parsed = parse(&fw, &LAYOUT, &dcache).unwrap();
    assert_eq!(parsed.blocks().nth(1).unwrap().target, Target::Memory);
    // Windows that are not usable.
    for (base, len) in [(0, 4), (0x5000_0000, 0), (0x7fff_f000, 0x2000)] {
        assert_eq!(
            check(&[(0, 4, 1)], &[Window { base, len }]),
            Err(FwError::Layout)
        );
    }
    // Overlap.
    assert_eq!(check(&[(0, 8, 2), (4, 4, 1)], &[]), Err(FwError::Overlap));
    // Count limit.
    let many: Vec<_> = (0..=MAX_BLOCKS as u32).map(|i| (i * 4, 4, 1)).collect();
    assert_eq!(check(&many, &[]), Err(FwError::TooMany));
    assert_eq!(check(&many[..MAX_BLOCKS], &[]), Ok(MAX_BLOCKS));
    // Layouts.
    for layout in [
        BlockLayout {
            size_word: 0,
            ..LAYOUT
        },
        BlockLayout {
            value_word: 4,
            ..LAYOUT
        },
        BlockLayout {
            header_words: 1000,
            ..LAYOUT
        },
    ] {
        assert_eq!(parse(&fw, &layout, &[]).err(), Some(FwError::Layout));
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 as u32
    }
}

#[test]
fn random_firmware_images_are_refused_or_in_bounds() {
    let mut rng = Rng(0x9e37_79b9);
    let interesting = [0, 4, 8, 0x3ffc, 0x4000, 0x1000_4000, 0x6000_0000, !3];
    let mut accepted = 0;
    for _ in 0..50_000 {
        let mut image = Vec::new();
        for _ in 0..rng.next() % 4 {
            let pick = |r: &mut Rng| interesting[r.next() as usize % interesting.len()];
            let size = if rng.next().is_multiple_of(2) {
                (rng.next() % 4 + 1) * 4
            } else {
                pick(&mut rng)
            };
            for w in [pick(&mut rng), size, rng.next(), rng.next()] {
                image.extend_from_slice(&w.to_le_bytes());
            }
            image.resize(image.len() + (size.min(64) as usize), 0);
        }
        image.truncate(image.len() - (rng.next() as usize % 8).min(image.len()));
        if let Ok(fw) = parse(&image, &LAYOUT, &[]) {
            accepted += 1;
            let total: usize = fw.blocks().map(|b| b.data.len() + 16).sum();
            assert_eq!(total, image.len());
            assert!(fw.blocks().all(|b| !b.data.is_empty()));
        }
    }
    assert!(accepted > 100, "{accepted}");
}

const TABLE: u32 = 0x6000_4000;
const fn field(queue: u32, field: u32) -> u64 {
    (TABLE_HEADER + queue * QUEUE_HEADER + field) as u64 * 4
}
const CMD_READ: u64 = field(0, READ_AT);
const CMD_WRITE: u64 = field(0, WRITE_AT);
const RSP_READ: u64 = field(1, READ_AT);
const RSP_WRITE: u64 = field(1, WRITE_AT);

/// A GMU that answers with whatever `answer` puts in the response queue.
struct Gmu {
    mem: HashMap<u64, u32>,
    info: u32,
    now: u64,
    answer: fn(&mut Gmu, u32),
}

impl Gmu {
    fn new(answer: fn(&mut Gmu, u32)) -> Self {
        Gmu {
            mem: HashMap::new(),
            info: 0,
            now: 0,
            answer,
        }
    }

    fn get(&self, offset: u64) -> u32 {
        self.mem
            .get(&(u64::from(TABLE) + offset))
            .copied()
            .unwrap_or(0)
    }

    fn put(&mut self, offset: u64, value: u32) {
        self.mem.insert(u64::from(TABLE) + offset, value);
    }

    fn respond(&mut self, words: &[u32]) {
        let at = self.get(RSP_WRITE);
        for (i, &w) in (0u32..).zip(words) {
            self.put(8192 + u64::from((at + i) % 1024) * 4, w);
        }
        self.put(RSP_WRITE, (at + words.len() as u32) % 1024);
    }

    fn ack(&mut self, sent: u32, error: u32) {
        self.respond(&[header(0, 3, 126) | 1 << 16, sent, error, PAD]);
    }
}

impl Bus for Gmu {
    fn read32(&mut self, _: Reg) -> u32 {
        self.info
    }
    fn write32(&mut self, at: Reg, value: u32) {
        assert_eq!(at.block, Block::Gmu);
        if at == crate::hfi::HOST2GMU_INTR_SET {
            // Take the message, then answer it.
            let read = self.get(CMD_READ);
            let head = self.get(4096 + u64::from(read) * 4);
            let size = (head >> 8 & 0xff).next_multiple_of(4);
            self.put(CMD_READ, (read + size) % 1024);
            (self.answer)(self, head);
            self.info = 1;
        } else {
            self.info &= !value;
        }
    }
    fn mem_read(&mut self, _: Space, addr: u64) -> u32 {
        self.mem.get(&addr).copied().unwrap_or(0)
    }
    fn mem_write(&mut self, _: Space, addr: u64, value: u32) {
        self.mem.insert(addr, value);
    }
    fn barrier(&mut self) {}
    fn delay_us(&mut self, us: u32) {
        self.now += u64::from(us);
    }
    fn now_us(&mut self) -> u64 {
        self.now
    }
}

fn hfi() -> Hfi<'static> {
    Hfi::new(TABLE, &[0, 1]).unwrap()
}

fn send(answer: fn(&mut Gmu, u32)) -> Result<(), HfiError> {
    let mut gmu = Gmu::new(answer);
    let mut h = hfi();
    h.init(&mut gmu);
    h.send(&mut gmu, 4, &[1, 2, 3, 4])
}

/// The table and first message of a running Adreno 690, and the ACKs of a 690
/// and a 618 (`docs/phase26/BRINGUP-VALUES.md`).
#[test]
fn hfi_matches_recorded_queues() {
    // Sequence number 1557, FW_VERSION.
    assert_eq!(header(1557, 2, 1), 0x6150_0201);
    let mut gmu = Gmu::new(|g, sent| g.ack(sent, 0));
    let mut h = Hfi::new(0x6000_8000, &[0, 1]).unwrap();
    h.init(&mut gmu);
    let at = |g: &Gmu, i: u64| g.mem.get(&(0x6000_8000 + i * 4)).copied();
    let recorded = [
        0,
        120,
        6,
        12,
        2,
        2, // table
        1,
        0x6000_9000,
        0xa00,
        1024,
        0,
        0,
        1,
        1,
        1,
        0,
        0,
        0, // commands
        1,
        0x6000_a000,
        0xa01,
        1024,
        0,
        0,
        1,
        1,
        1,
        0,
        0,
        0, // responses
    ];
    for (i, want) in (0u64..).zip(recorded) {
        assert_eq!(at(&gmu, i), Some(want), "word {i}");
    }
    assert_eq!(at(&gmu, 30), None);

    h = hfi();
    h.init(&mut gmu);
    h.send(&mut gmu, 4, &[1, 2, 3, 4]).unwrap();
    // The size does not count the padding: five words, sent as eight.
    assert_eq!(gmu.get(4096), 5 << 8 | 4);
    assert_eq!(
        [gmu.get(4096 + 20), gmu.get(4096 + 24), gmu.get(4096 + 28)],
        [PAD; 3]
    );
    assert_eq!(gmu.get(CMD_WRITE), 8);

    // The 618 answers with type 2 and an extra word.
    assert_eq!(
        send(|g, s| g.respond(&[0x6122_047e, s, 0, 0x0e55_0e55])),
        Ok(())
    );
    // Newer firmware repeats the id of the message; another id is no ACK.
    assert_eq!(
        send(|g, s| g.respond(&[header(0, 3, 4) | 1 << 16, s, 0, PAD])),
        Ok(())
    );
    assert_eq!(
        send(|g, s| g.respond(&[header(0, 3, 5) | 1 << 16, s, 0, PAD])),
        Err(HfiError::Timeout)
    );
    // A message without a payload.
    assert_eq!(h.send(&mut gmu, 10, &[]), Ok(()));
}

#[test]
fn hfi_queues_wrap_and_number_messages() {
    let mut gmu = Gmu::new(|g, sent| g.ack(sent, 0));
    let mut h = hfi();
    h.init(&mut gmu);
    for i in 0..5000u32 {
        let before = gmu.get(CMD_WRITE);
        h.send(&mut gmu, 30, &[i]).unwrap();
        // The sequence number has twelve bits.
        let sent = gmu.get(4096 + u64::from(before) * 4);
        assert_eq!(sent >> 20, i & 0xfff);
    }
}

#[test]
fn hfi_refuses_corrupt_queues() {
    assert_eq!(send(|g, s| g.ack(s, 0)), Ok(()));
    assert_eq!(send(|g, s| g.ack(s, 7)), Err(HfiError::Rejected(7)));
    assert_eq!(send(|_, _| {}), Err(HfiError::Timeout));
    // Another message first, then the ACK.
    assert_eq!(
        send(|g, s| {
            g.respond(&[header(0, 2, 99), 0, PAD, PAD]);
            g.ack(s, 0);
        }),
        Ok(())
    );
    let corrupt: [fn(&mut Gmu, u32); 7] = [
        // Write index out of range.
        |g, _| g.put(RSP_WRITE, 1024),
        |g, _| g.put(RSP_READ, u32::MAX),
        // Size zero, and larger than what was published.
        |g, _| g.respond(&[0, 0, 0, 0]),
        |g, _| g.respond(&[header(0, 8, 99), 0, 0, 0]),
        // An ACK for something else, a short one, and two.
        |g, s| g.ack(s ^ 1 << 20, 0),
        |g, s| g.respond(&[header(0, 2, 126) | 1 << 16, s, 0, 0]),
        |g, s| {
            g.ack(s, 0);
            g.ack(s, 0);
        },
    ];
    for (i, answer) in corrupt.into_iter().enumerate() {
        assert_eq!(send(answer), Err(HfiError::Corrupt), "{i}");
    }
}

#[test]
fn hfi_limits() {
    let mut gmu = Gmu::new(|g, s| g.ack(s, 0));
    let mut h = hfi();
    h.init(&mut gmu);
    assert_eq!(h.send(&mut gmu, 4, &[0; 255]), Err(HfiError::Length));
    // A command queue the GMU never drains.
    gmu.put(CMD_READ, 1);
    assert_eq!(h.send(&mut gmu, 4, &[0]), Err(HfiError::Full));
    gmu.put(CMD_READ, 1024);
    assert_eq!(h.send(&mut gmu, 4, &[0]), Err(HfiError::Corrupt));
    let ids: &[u8] = &[0, 1];
    for (table, ids) in [
        (0, ids),
        (TABLE + 4, ids),
        (0xffff_f000, ids),
        (TABLE, &[0]),
        (TABLE, &[0, 1, 2, 3]),
        (TABLE, &[1, 0]),
        (TABLE, &[0, 1, 1]),
    ] {
        assert_eq!(Hfi::new(table, ids).err(), Some(HfiError::Layout));
    }
}

fn context(order: &[SmmuReg]) -> Context<'_> {
    Context {
        bank: 0,
        smr_index: 0,
        offsets: [0, 4, 8, 12, 16, 20, 24, 28, 32, 36, 40],
        fsr: 44,
        cba2r: 7,
        cbar: 1,
        tcr2: 8,
        asid: 3,
        table_root: 0x8000_1000,
        tcr: 2,
        mair0: 3,
        mair1: 4,
        sctlr_enabled: 5,
        sctlr_disabled: 0,
        s2cr: 6,
        smr_encode: |id, mask| mask << 16 | id,
        smr_invalid: 0,
        order,
    }
}

#[test]
fn smmu_plan_keeps_its_order() {
    use SmmuReg::*;
    let plan = context(&SmmuReg::ALL).plan((5, 0x400)).unwrap();
    assert_eq!(
        plan.map(|w| w.value),
        [7, 1, 8, 0x8000_1000, 0x3_0000, 2, 3, 4, 5, 6, 0x0400_0005]
    );
    for order in [
        // Translation enabled before the table is set.
        [
            Cba2r, Cbar, Tcr2, Sctlr, Ttbr0Lo, Ttbr0Hi, Tcr, Mair0, Mair1, S2cr, Smr,
        ],
        // The table format is set too late.
        [
            Cbar, Tcr2, Ttbr0Lo, Ttbr0Hi, Tcr, Mair0, Mair1, Sctlr, Cba2r, S2cr, Smr,
        ],
        // Stream routed before translation is enabled.
        [
            Cba2r, Cbar, Tcr2, Ttbr0Lo, Ttbr0Hi, Tcr, Mair0, Mair1, S2cr, Sctlr, Smr,
        ],
        [
            Cba2r, Cbar, Tcr2, Ttbr0Lo, Ttbr0Hi, Tcr, Mair0, Mair1, Sctlr, Smr, S2cr,
        ],
        // One register twice.
        [
            Cba2r, Cbar, Tcr2, Cbar, Ttbr0Hi, Tcr, Mair0, Mair1, Sctlr, S2cr, Smr,
        ],
    ] {
        assert_eq!(context(&order).plan((0, 1)).err(), Some(SmmuError::Order));
    }
    assert_eq!(
        context(&SmmuReg::ALL[..10]).plan((0, 1)).err(),
        Some(SmmuError::Order)
    );
    let bad = |change: fn(&mut Context<'_>)| {
        let mut c = context(&SmmuReg::ALL);
        change(&mut c);
        c.plan((0, 1)).err().unwrap()
    };
    for bank in 5..=7 {
        let mut c = context(&SmmuReg::ALL);
        c.bank = bank;
        assert_eq!(c.plan((0, 1)).err(), Some(SmmuError::Bank));
    }
    assert_eq!(bad(|c| c.asid = 0), SmmuError::Asid);
    assert_eq!(bad(|c| c.table_root = 0), SmmuError::TableRoot);
    assert_eq!(bad(|c| c.table_root = 1 << 48), SmmuError::TableRoot);
    assert_eq!(bad(|c| c.offsets[1] = 0), SmmuError::Offsets);
    assert_eq!(bad(|c| c.fsr = 8), SmmuError::Offsets);
    assert_eq!(bad(|c| c.sctlr_disabled = 5), SmmuError::Values);
    assert_eq!(bad(|c| c.smr_invalid = 1 << 16), SmmuError::Values);
}

/// `IDR1`, addresses and register values recorded on an Adreno 690 with the
/// same SMMU-500 (`docs/phase26/BRINGUP-VALUES.md`).
#[test]
fn smmu_offsets_match_a_recorded_sequence() {
    let g = Geometry::from_idr1(0x3000_0007);
    assert_eq!((g.page, g.banks_at, g.banks), (0x1000, 0x1_0000, 7));
    let (offsets, fsr) = g.offsets(1, 2);
    let at = |r: SmmuReg| offsets[r as usize];
    assert_eq!(at(SmmuReg::Cbar), 0x1004);
    assert_eq!(at(SmmuReg::Cba2r), 0x1804);
    assert_eq!(at(SmmuReg::Sctlr), 0x1_1000);
    assert_eq!(at(SmmuReg::Ttbr0Lo), 0x1_1020);
    assert_eq!(at(SmmuReg::Smr), 0x808);
    assert_eq!(at(SmmuReg::S2cr), 0xc08);
    assert_eq!(fsr, 0x1_1058);
    assert_eq!(smmu::smr_encode(5, 0xc00), 0x8c00_0005);
    assert_eq!(smmu::s2cr_translate(1), 1);
    // 64 KiB pages, two per half.
    let g = Geometry::from_idr1(0x8000_0001);
    assert_eq!((g.page, g.banks_at), (0x1_0000, 0x2_0000));
}

struct Refuser(Vec<PasCall>);

impl Scm for Refuser {
    fn call(&mut self, call: &PasCall) -> i32 {
        self.0.push(*call);
        -1
    }
    fn load_segments(&mut self, _: u64, _: u32) -> bool {
        unreachable!("nothing is loaded after a refusal")
    }
}

#[test]
fn pas_gate_refuses_images_and_latches() {
    let good = ZapImage {
        metadata_phys: 0x9000_0000,
        load_size: 0x2000,
        relocatable: false,
    };
    let mut scm = Refuser(Vec::new());
    let mut gate = PasGate::new();
    for image in [
        ZapImage {
            metadata_phys: 0,
            ..good
        },
        ZapImage {
            metadata_phys: 2,
            ..good
        },
        ZapImage {
            load_size: 0,
            ..good
        },
        ZapImage {
            load_size: 0x2001,
            ..good
        },
    ] {
        assert_eq!(gate.authenticate(&mut scm, &image), Err(PasError::Image));
    }
    assert!(scm.0.is_empty());
    for _ in 0..3 {
        assert_eq!(
            gate.authenticate(&mut scm, &good),
            Err(PasError::Refused(-1))
        );
    }
    assert_eq!(scm.0.len(), 1);
}

#[test]
fn rpmh_entries_name_their_sources() {
    use crate::rpmh::{PDC_ENABLE, RSC_HEAD, RSC_SEQ_MEM, RSC_SEQ_START};
    let all = RSC_HEAD
        .iter()
        .chain(core::iter::once(&RSC_SEQ_START))
        .chain(&RSC_SEQ_MEM)
        .chain(&PDC_ENABLE);
    for e in all {
        assert!(e.source.starts_with("summary s3"), "{}", e.source);
        assert!(matches!(e.write.reg.block, Block::Rscc | Block::Pdc));
    }
}

#[test]
fn the_phone_image_headers_are_accepted() {
    // Block headers of this phone's `a650_gmu.bin`, with made-up data.
    let head = |w: [u32; 4]| w.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    let maps = [
        [0, 0, 1, 0x200],
        [0x200, 0, 1, 0x200],
        [0x400, 0, 1, 0x3c00],
        [0x4000, 0, 1, 0x8000],
        [0x1000_4000, 0, 1, 0x3fe0],
        [0x1000_7fdc, 0, 1, 0x24],
        [0x14_4000, 0, 1, 0x1_3000],
        [0x15_7000, 0, 1, 0x9000],
        [0x6000_0000, 0, 7, 0x1000],
    ];
    let loads = [
        (0, 0xc0),
        (0x200, 0x140),
        (0x400, 0x370c),
        (0x4000, 0x55d0),
        (0x15_7000, 0x398),
        (0x1000_4000, 0xec0),
        (0x1000_7fdc, 0x18),
    ];
    let build = |maps: &[[u32; 4]]| {
        let mut image: Vec<u8> = maps.iter().flat_map(|m| head(*m)).collect();
        for (addr, len) in loads {
            image.extend(head([addr, len, 0xefbe_adde, 0xefbe_adde]));
            image.resize(image.len() + len as usize, 0x5a);
        }
        image
    };
    let layout = crate::gmu_fw::A650_LAYOUT;
    let image = build(&maps);
    assert_eq!(image.len(), 41_548);
    let fw = parse(&image, &layout, &[]).unwrap();
    assert_eq!((fw.maps().count(), fw.blocks().count()), (9, 7));
    let memory: Vec<u32> = fw
        .maps()
        .filter(|m| m.target == Target::Memory)
        .map(|m| m.addr)
        .collect();
    assert_eq!(memory, [0x4000, 0x14_4000, 0x15_7000, 0x6000_0000]);

    let bad = |change: fn(&mut Vec<[u32; 4]>)| {
        let mut m = maps.to_vec();
        change(&mut m);
        parse(&build(&m), &layout, &[]).err()
    };
    // Data without memory listed for it.
    assert_eq!(bad(|m| m.truncate(7)), Some(FwError::OutOfWindow));
    assert_eq!(bad(|m| m[7][3] = 0x100), Some(FwError::OutOfWindow));
    assert_eq!(bad(|m| m[7][3] = 0), Some(FwError::Size));
    assert_eq!(bad(|m| m[7][2] = 2), Some(FwError::Size));
    assert_eq!(bad(|m| m[7][0] = 0x7fff_f000), Some(FwError::OutOfWindow));
    assert_eq!(bad(|m| m[7][0] = 0x14_5000), Some(FwError::Overlap));
    assert_eq!(
        bad(|m| m.extend([[0x20_0000, 0, 1, 0]; 1])),
        Some(FwError::Size)
    );
}
