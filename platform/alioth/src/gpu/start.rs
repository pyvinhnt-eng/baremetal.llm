//! `bmllm.gpu=start`: run the bring-up once. Only in `gpu-start` builds.
//!
//! The three firmware files are the owner's own. They are read from `/gpu/` on
//! the model disk, or are in the image with `gpu-fw-embedded`. Only the exact files of this phone are accepted.

extern crate alloc;

#[cfg(not(feature = "gpu-fw-embedded"))]
use alloc::vec;
use alloc::vec::Vec;

use adreno::bringup::{self, *};
use adreno::bus::{Block, Bus, Reg, Space};
use adreno::pas::{PasCall, PasGate, Scm, ZapImage, ZAP_REGION};
use adreno::registers::A650_CHIP_ID;
use adreno::smmu::{self, Context, Geometry, SmmuReg};
use adreno::state::ResourceObservation;
use adreno::{a650, gmu_fw, rpmh, zap};
use device_memory::{Barrier, CpuVirt, PlatformMemory};
use platform_qemu_virt::fdt::MemoryRegion;
#[cfg(not(feature = "gpu-fw-embedded"))]
use storage_api::FileStore;

use super::map::address;
use super::memory::{self, Layout};
use super::probe::{Found, Tables};

/// No start above this; the GPU sessions under Android stop at 65 C.
const MAX_START_MC: i32 = 60_000;
/// How often an interrupted secure call is resumed.
const MAX_RESUMES: u32 = 10_000;

/// Path, size and SHA-256 of a firmware file.
type File = (&'static str, usize, [u8; 32]);

const fn hex(s: &str) -> [u8; 32] {
    const fn digit(c: u8) -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => panic!("not a hex digit"),
        }
    }
    let s = s.as_bytes();
    assert!(s.len() == 64);
    let mut out = [0; 32];
    let mut i = 0;
    while i < 32 {
        out[i] = digit(s[2 * i]) << 4 | digit(s[2 * i + 1]);
        i += 1;
    }
    out
}

const GMU: File = (
    "/gpu/a650_gmu.bin",
    41_548,
    hex("df79fa8482fcc7587bb239b9c9e2b24bce4729893b990fe3f82b30da8175b01c"),
);
const SQE: File = (
    "/gpu/a650_sqe.fw",
    31_632,
    hex("b4c27420fd6a5c6b511b254cc0fad8cdd40eea38ceb3418f895a1084f4460487"),
);
const ZAP: File = (
    "/gpu/a650_zap.elf",
    13_964,
    hex("fd341b5a6ce005348e19e2dda282621eec330cef992d6ac77cb7b8b016830750"),
);

/// The GMU, SQE and ZAP files.
#[cfg(feature = "gpu-fw-embedded")]
fn load() -> Result<[Vec<u8>; 3], &'static str> {
    const GMU_FILE: &[u8] = include_bytes!(concat!(env!("BMLLM_GPU_FW"), "/a650_gmu.bin"));
    const SQE_FILE: &[u8] = include_bytes!(concat!(env!("BMLLM_GPU_FW"), "/a650_sqe.fw"));
    const ZAP_FILE: &[u8] = include_bytes!(concat!(env!("BMLLM_GPU_FW"), "/a650_zap.elf"));
    let check = |data: &[u8], file: &File| {
        if data.len() != file.1 || benchmark::sha256::sha256(data) != file.2 {
            return Err("firmware file is not this phone's");
        }
        Ok(data.to_vec())
    };
    Ok([
        check(GMU_FILE, &GMU)?,
        check(SQE_FILE, &SQE)?,
        check(ZAP_FILE, &ZAP)?,
    ])
}

/// The GMU, SQE and ZAP files.
#[cfg(not(feature = "gpu-fw-embedded"))]
fn load() -> Result<[Vec<u8>; 3], &'static str> {
    crate::ufs_dsu::with_store(|store| {
        Ok([read(store, &GMU)?, read(store, &SQE)?, read(store, &ZAP)?])
    })?
}

#[cfg(not(feature = "gpu-fw-embedded"))]
fn read(store: &mut dyn FileStore, file: &File) -> Result<Vec<u8>, &'static str> {
    let (path, len, sha) = file;
    if store.size(path).map_err(|_| "firmware file missing")? != *len as u64 {
        return Err("firmware file has another size");
    }
    let mut data = vec![0; *len];
    let mut at = 0;
    while at < data.len() {
        match store.read_at(path, at as u64, &mut data[at..]) {
            Ok(n) if n > 0 => at += n,
            _ => return Err("firmware file cannot be read"),
        }
    }
    if benchmark::sha256::sha256(&data) != *sha {
        return Err("firmware file is not this phone's");
    }
    Ok(data)
}

fn dsb() {
    // SAFETY: a barrier without memory operands.
    unsafe { core::arch::asm!("dsb sy", options(nostack)) };
}

/// The pool: identity mapped, non-cacheable, used by nothing else.
struct Pool;

impl PlatformMemory for Pool {
    fn line_size(&self) -> u64 {
        64
    }
    fn read(&mut self, va: CpuVirt, out: &mut [u8]) {
        for (at, b) in (va.get()..).zip(out) {
            // SAFETY: `Layout` passes addresses inside the pool only.
            *b = unsafe { (at as *const u8).read_volatile() };
        }
    }
    fn write(&mut self, va: CpuVirt, data: &[u8]) {
        for (at, b) in (va.get()..).zip(data) {
            // SAFETY: as above.
            unsafe { (at as *mut u8).write_volatile(*b) };
        }
    }
    // Non-cacheable: nothing to maintain.
    fn clean(&mut self, _: CpuVirt, _: u64) {}
    fn invalidate(&mut self, _: CpuVirt, _: u64) {}
    fn clean_invalidate(&mut self, _: CpuVirt, _: u64) {}
    fn barrier(&mut self, _: Barrier) {
        dsb();
    }
}

/// The registers and shared memory, for [`with_device`]'s device.
pub struct Hardware<'l> {
    layout: &'l Layout,
    /// Accesses outside every block or mapping. They are not made.
    refused: u32,
    /// Trace no more accesses.
    quiet: bool,
    /// The last registers read, so that a poll is traced once.
    polled: [Option<Reg>; 4],
    /// The last traced accesses: register, value written.
    last: [Option<(Reg, Option<u32>)>; KEPT],
    count: usize,
}

/// Accesses shown after a failure.
const KEPT: usize = 24;

/// The GMU's instruction and data memory, loaded in thousands of words.
const TCM: core::ops::Range<u32> = 0x1_b400..0x1_f400;

impl Hardware<'_> {
    /// Written before the access, so that the last line names the one that
    /// hung the bus.
    fn trace(&mut self, r: Reg, write: Option<u32>) {
        if self.quiet || (self.polled.contains(&Some(r)) && write.is_none()) {
            return;
        }
        let bulk = r.block == Block::Gmu && TCM.contains(&r.offset);
        if !bulk {
            self.last[self.count % KEPT] = Some((r, write));
            self.count += 1;
        }
        match write {
            Some(_) if bulk => {}
            Some(v) => {
                self.polled = [None; 4];
                crate::uart::trace(format_args!("W {:?} {:x} {v:x}\n", r.block, r.offset));
            }
            None => {
                self.polled.rotate_right(1);
                self.polled[0] = Some(r);
                crate::uart::trace(format_args!("R {:?} {:x}\n", r.block, r.offset));
            }
        }
    }
    /// What happened last, and the message queues. Reads only the pool.
    fn report(&mut self) {
        for i in self.count.saturating_sub(KEPT)..self.count {
            if let Some((r, write)) = self.last[i % KEPT] {
                crate::uart::print(format_args!(
                    "BMLLM: gpu last {:?} {:x} {write:x?}\n",
                    r.block, r.offset
                ));
            }
        }
        let table = u64::from(memory::HFI_TABLE);
        // The table with two queue headers, then the start of both queues.
        for (name, at, len) in [
            ("table", table, 32),
            ("sent", table + 0x1000, 8),
            ("received", table + 0x2000, 24),
        ] {
            for line in (0..len).step_by(8) {
                let words: [u32; 8] =
                    core::array::from_fn(|i| self.mem_read(Space::Gmu, at + 4 * (line + i as u64)));
                crate::uart::print(format_args!("BMLLM: gpu {name}+{line} {words:x?}\n"));
            }
        }
    }
    fn known(&mut self, at: Option<usize>) -> Option<usize> {
        self.refused += u32::from(at.is_none());
        at
    }
    fn shared(&mut self, space: Space, addr: u64) -> Option<usize> {
        let at = self.layout.word(space, addr).map(|a| a as usize);
        self.known(at)
    }
}

impl Bus for Hardware<'_> {
    fn read32(&mut self, r: Reg) -> u32 {
        self.trace(r, None);
        // SAFETY: `address` returns only aligned registers of the GPU's
        // blocks, which are mapped as device memory. The bring-up reads a
        // block only after it powered it.
        self.known(address(r))
            .map_or(0, |a| unsafe { super::read_register(a) })
    }
    fn write32(&mut self, r: Reg, value: u32) {
        self.trace(r, Some(value));
        if let Some(a) = self.known(address(r)) {
            // SAFETY: as above; this is the only user of these blocks.
            unsafe { super::write_register(a, value) };
        }
    }
    fn mem_read(&mut self, space: Space, addr: u64) -> u32 {
        // SAFETY: `Layout::word` returns only aligned words of the pool.
        self.shared(space, addr)
            .map_or(0, |a| unsafe { (a as *const u32).read_volatile() })
    }
    fn mem_write(&mut self, space: Space, addr: u64, value: u32) {
        if let Some(a) = self.shared(space, addr) {
            // SAFETY: as above.
            unsafe { (a as *mut u32).write_volatile(value) };
        }
    }
    fn barrier(&mut self) {
        dsb();
    }
    fn delay_us(&mut self, us: u32) {
        let end = self.now_us() + u64::from(us) + 1;
        while self.now_us() < end {
            core::hint::spin_loop();
        }
    }
    fn now_us(&mut self) -> u64 {
        let (count, freq): (u64, u64);
        // SAFETY: both are readable timer registers without side effects.
        unsafe {
            core::arch::asm!("isb", "mrs {}, cntvct_el0", "mrs {}, cntfrq_el0",
                out(reg) count, out(reg) freq, options(nostack));
        }
        count / (freq / 1_000_000).max(1)
    }
}

struct SecureWorld<'z> {
    segment: &'z [u8],
}

impl Scm for SecureWorld<'_> {
    fn call(&mut self, call: &PasCall) -> i32 {
        let args = call.args();
        crate::uart::trace(format_args!("SMC {:x} {args:x?}\n", call.function_id()));
        let arg = |i: usize| args.get(i).copied().unwrap_or(0);
        let mut x0 = u64::from(call.function_id());
        let mut session = 0u64;
        for _ in 0..MAX_RESUMES {
            let result: u64;
            dsb();
            // SAFETY: a secure monitor call by the SMC calling convention; the
            // caller-saved registers are declared. The buffers are the pool
            // and the reserved ZAP region, which nothing else uses.
            unsafe {
                core::arch::asm!("smc #0",
                    inout("x0") x0,
                    inout("x1") call.arg_info() => result,
                    inout("x2") arg(0) => _,
                    inout("x3") arg(1) => _,
                    inout("x4") arg(2) => _,
                    inout("x5") 0u64 => _,
                    inout("x6") session,
                    clobber_abi("C"), options(nostack));
            }
            match x0 {
                // Interrupted: call again with 1 and the same session.
                1 => {}
                0 => return i32::try_from(result).unwrap_or(i32::MAX),
                // A negative error is never 0, so it counts as a refusal.
                error => return error as i32,
            }
        }
        i32::MIN
    }

    fn load_segments(&mut self, base: u64, size: u32) -> bool {
        if (base, size as usize >= self.segment.len()) != (ZAP_REGION.0, true)
            || size > ZAP_REGION.1
        {
            return false;
        }
        let words = self.segment.chunks_exact(4);
        let words = words.map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        let at = (base..base + u64::from(size)).step_by(4);
        for (at, w) in at.zip(words.chain(core::iter::repeat(0))) {
            // SAFETY: inside the region the device tree reserves for this
            // image, checked by the caller of `run`.
            unsafe { (at as *mut u32).write_volatile(w) };
        }
        crate::mmu::clean_invalidate_range(base as usize, (base + u64::from(size)) as usize);
        dsb();
        true
    }
}

fn context(bank: u32, root: u64) -> Context<'static> {
    let (offsets, fsr) = Geometry::from_idr1(a650::SMMU_IDR1).offsets(bank, bank);
    Context {
        bank,
        smr_index: bank,
        offsets,
        fsr,
        cba2r: smmu::CBA2R_VA64,
        cbar: smmu::CBAR_STAGE1,
        tcr2: a650::SMMU_TCR2,
        table_root: root,
        asid: bank as u16 + 1,
        tcr: a650::SMMU_TCR,
        mair0: a650::SMMU_MAIR0,
        mair1: 0,
        sctlr_enabled: a650::SMMU_SCTLR,
        sctlr_disabled: 0,
        s2cr: a650::SMMU_S2CR_SHARE | smmu::s2cr_translate(bank),
        smr_encode: smmu::smr_encode,
        smr_invalid: 0,
        order: &SmmuReg::ALL,
    }
}

/// The settings of the one start. `attempt` has checked what `resources`
/// states.
fn config<'a>(
    layout: &Layout,
    gmu_image: &'a [u8],
    sqe_image: &'a [u8],
    zap: &zap::Zap<'_>,
    tables: &'a Tables,
) -> Config<'a> {
    Config {
        // This image boots only on this board, whose device tree has this id.
        chip_id: A650_CHIP_ID,
        resources: ResourceObservation {
            zap_region_reserved: true,
            cmd_db_mapped: true,
            thermal_reader_working: true,
        },
        gmu_image,
        sqe_image,
        zap: ZapImage {
            metadata_phys: layout.metadata,
            load_size: zap.load_size,
            relocatable: zap.relocatable,
        },
        power: PowerParams {
            cbcr_enable: 1,
            cbcr_off: 1 << 31,
            cbcr_timeout_us: 200,
            gdsc_on: 1 << 31,
            gmu_sleep_wake_mask: 0xff0,
            gmu_sleep_wake_value: 0xff0,
            gmu_clock: &a650::GMU_CLOCK,
        },
        smmu: SmmuParams {
            setup: &[],
            idr1: a650::SMMU_IDR1,
            gpu: context(1, layout.gpu_root),
            gmu: context(0, layout.gmu_root),
        },
        rsc: RscParams {
            hidden_tcs_addr: 0,
            hidden_tcs_data: 0,
            match_lo: 0x4510,
            match_hi: 0x4514,
            rest: &rpmh::RSC_REST,
        },
        gmu: GmuParams {
            layout: gmu_fw::A650_LAYOUT,
            extra_windows: &[],
            rpmh_wake: None,
            ahb_fence_range0: a650::AHB_FENCE_RANGE_0,
            pwr_col_cp_msg: memory::GMU_LOG_WORD,
            gbif_list: &a650::GBIF_START,
            rpmh_ctrl: a650::RPMH_CTRL,
            expected_init_result: a650::init_result,
        },
        hfi: HfiParams {
            table: memory::HFI_TABLE,
            queue_ids: &[0, 1],
            perf_table: &tables.perf,
            bw_table: &tables.bw,
            core_fw_start: &[0],
            // Acknowledge, the lowest speed, no bus vote.
            gx_vote: &[1, 1, 0xff],
            cmd_db_bw_addrs: tables.addrs,
        },
        cp: CpParams {
            oob: a650::OOB_GPU,
            init_before_hang_detect: &a650::INIT,
            hang_detect: &a650::HANG_DETECT,
            protect: &a650::PROTECT,
            init_after_protect: &a650::AFTER_PROTECT,
            rbbm_idle_ignore: 1,
            rb_cntl: a650::RB_CNTL,
            fence_dropped: !0,
            fence_retries: 10,
            ucode_va: memory::UCODE_VA,
            ring_va: memory::RING_VA,
            rptr_va: memory::RPTR_VA,
            ib_va: memory::IB_VA,
            fence_va: memory::FENCE_VA,
            test_va: memory::TEST_VA,
        },
        stop: StopParams {
            force_off: &[],
            gbif_halt: 1,
            timeout_us: 1000,
        },
    }
}

/// Read, check, run once, report.
pub fn run(found: Found, pool: Option<MemoryRegion>, zap_reserved: bool, level: u32) {
    match attempt(found, pool, zap_reserved) {
        Ok(Some(up)) => {
            started(up, level);
            crate::uart::print(format_args!(
                "BMLLM: gpu done; reset the phone after this boot\n"
            ));
        }
        Ok(None) => {}
        Err(why) => crate::uart::print(format_args!("BMLLM: gpu start refused: {why}\n")),
    }
}

/// What the boot found, for [`device`]: pool, ZAP region reserved, speed.
#[cfg(feature = "gpu-infer")]
type Kept = (Found, Option<MemoryRegion>, bool, u32);
#[cfg(feature = "gpu-infer")]
static KEPT_FOR_LATER: spin_mutex::Mutex<Option<Kept>> = spin_mutex::Mutex::new(None);

#[cfg(feature = "gpu-infer")]
pub(super) fn keep(found: Found, pool: Option<MemoryRegion>, zap_reserved: bool, level: u32) {
    *KEPT_FOR_LATER.lock() = Some((found, pool, zap_reserved, level));
}

/// Whether [`device`] has not been called in a boot with `bmllm.gpu=infer`.
#[cfg(feature = "gpu-infer")]
pub fn available() -> bool {
    KEPT_FOR_LATER.lock().is_some()
}

/// The running GPU as `gpu_runner`'s device.
#[cfg(feature = "gpu-infer")]
pub type Device = super::compute::Device<'static, 'static, Hardware<'static>>;

/// Start the GPU, once in a boot.
#[cfg(feature = "gpu-infer")]
pub fn device() -> Result<Device, &'static str> {
    // A warm GPU is refused before anything is used up: it can be asked again.
    if super::temperature().is_some_and(|t| t >= MAX_START_MC) {
        return Err("GPU too warm");
    }
    let kept = KEPT_FOR_LATER.lock().take();
    let (found, pool, zap_reserved, level) = kept.ok_or("no `bmllm.gpu=infer` at boot")?;
    let up = attempt(found, pool, zap_reserved)?.ok_or("the GPU did not start")?;
    powered(up, level)
}

/// Keep the GPU powered, at speed `level`.
#[cfg(feature = "gpu-infer")]
fn powered(up: Up, level: u32) -> Result<Device, &'static str> {
    let Up {
        hardware,
        mut ready,
        cfg,
        layout,
    } = up;
    let speed = ready
        .hold(hardware, &cfg.cp)
        .and_then(|()| ready.speed(hardware, level));
    if let Err(e) = speed {
        crate::uart::trace(format_args!("BMLLM: gpu FAILED: {e:?}\n"));
        return Err("the GPU did not take its speed");
    }
    hardware.quiet = true;
    let (at, len) = (layout.arena as usize, layout.arena_len as usize);
    // SAFETY: `attempt` checked that the region holds the arena, which the
    // boot set aside for this and mapped non-cacheable; `Layout::build` gave
    // it to the GPU at `ARENA_VA`. This is its only user.
    Ok(unsafe { super::compute::Device::new(hardware, ready, &cfg.cp, at, len, level) })
}

/// A GPU that came up. What it uses is never freed: it can only be stopped by
/// resetting the phone.
#[cfg_attr(not(feature = "gpu-infer"), allow(dead_code))]
struct Up {
    hardware: &'static mut Hardware<'static>,
    ready: Ready<'static>,
    cfg: &'static Config<'static>,
    layout: &'static Layout,
}

fn forever<T>(value: T) -> &'static mut T {
    alloc::boxed::Box::leak(alloc::boxed::Box::new(value))
}

/// `None`: it did not come up, and why is printed.
fn attempt(
    found: Found,
    pool: Option<MemoryRegion>,
    zap_reserved: bool,
) -> Result<Option<Up>, &'static str> {
    let found: &'static Found = forever(found);
    let tables = found.tables.as_ref().map_err(|_| "no voltage table")?;
    let temperature = super::temperature().ok_or("no GPU temperature")?;
    if temperature >= MAX_START_MC {
        return Err("GPU too warm");
    }
    if !zap_reserved {
        return Err("the ZAP region is not reserved");
    }
    let pool = pool
        .filter(|p| p.size >= memory::region_size(0))
        .ok_or("no memory was set aside")?;
    let arena_len = pool.size.saturating_sub(memory::ARENA_AT);
    let [gmu_image, sqe_image, zap_file] = load()?.map(|file| &*file.leak());
    let firmware = gmu_fw::parse(gmu_image, &gmu_fw::A650_LAYOUT, &[])
        .map_err(|_| "GMU firmware not understood")?;
    let zap = zap::parse(zap_file).map_err(|_| "ZAP file not understood")?;
    let layout = Layout::build(&mut Pool, pool.base, arena_len, firmware.maps())
        .map_err(|_| "GPU memory does not fit")?;
    let layout: &'static Layout = forever(layout);
    if (zap.headers.len() + zap.hashes.len()) as u64 > memory::METADATA_LEN {
        return Err("ZAP headers do not fit");
    }
    Pool.write(CpuVirt::new(layout.metadata), zap.headers);
    let after = layout.metadata + zap.headers.len() as u64;
    Pool.write(CpuVirt::new(after), zap.hashes);
    dsb();

    let zap: &'static zap::Zap<'static> = forever(zap);
    let cfg: &'static Config<'static> = forever(config(layout, gmu_image, sqe_image, zap, tables));
    let hardware = forever(Hardware {
        layout,
        refused: 0,
        quiet: false,
        polled: [None; 4],
        last: [None; KEPT],
        count: 0,
    });
    let mut world = SecureWorld {
        segment: zap.segment,
    };
    crate::uart::print(format_args!(
        "BMLLM: gpu start: {} C, pool {:#x}\n",
        temperature / 1000,
        pool.base
    ));
    // The host must be listening before anything can hang.
    if !crate::usb::flush(20 * 19_200_000) {
        return Err("nobody reads the USB console");
    }
    match bringup::run(hardware, &mut world, &mut PasGate::new(), cfg) {
        Ok(ready) => {
            crate::uart::print(format_args!(
                "BMLLM: gpu READY fences={} refused_accesses={}\n",
                ready.fences.issued(),
                hardware.refused
            ));
            Ok(Some(Up {
                hardware,
                ready,
                cfg,
                layout,
            }))
        }
        Err(f) => {
            crate::uart::print(format_args!(
                "BMLLM: gpu FAILED {:x?} {:?}\nBMLLM: gpu reset={:?}\nBMLLM: gpu {:x?}\n",
                f.fault, f.stopped, f.reset, f.diagnostics
            ));
            hardware.report();
            Ok(None)
        }
    }
}

#[cfg(not(feature = "gpu-suite"))]
fn started(_: Up, _: u32) {}

/// Run the kernels against their vectors at speed `level`.
#[cfg(feature = "gpu-suite")]
fn started(up: Up, level: u32) {
    let run = powered(up, 1)
        .map_err(alloc::string::String::from)
        .and_then(gpu_runner::gpu::Runner::new);
    let mut run = match run {
        Ok(run) => run,
        Err(e) => {
            crate::uart::trace(format_args!("BMLLM: gpu suite FAILED: {e}\n"));
            return;
        }
    };
    // The slowest speed first; a faster one only once that is right.
    for level in [1, level].iter().take(1 + usize::from(level > 1)) {
        crate::uart::trace(format_args!("BMLLM: gpu suite at level {level}\n"));
        run.dev.bus.quiet = false;
        if let Err(e) = run.dev.speed(*level) {
            crate::uart::trace(format_args!("BMLLM: gpu suite FAILED: {e:?}\n"));
            return;
        }
        run.dev.bus.quiet = true;
        let done = super::suite::suite(&mut run, &mut |line| {
            crate::uart::trace(format_args!("BMLLM: gpu suite {line}\n"));
        });
        if let Err(e) = done {
            crate::uart::trace(format_args!("BMLLM: gpu suite FAILED: {e}\n"));
            return;
        }
        crate::uart::trace(format_args!(
            "BMLLM: gpu suite PASS at level {level}, {} submissions, hottest {:?} mC\n",
            run.submissions, run.heat.max_mc
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::super::memory::tests::{Ram, BASE};
    use super::*;
    use adreno::bus::reg;
    use std::collections::HashMap;

    extern crate std;

    /// Registers that keep what was written, powered and idle, with no GMU
    /// behind them; memory behind the real layout.
    struct Fake<'l> {
        layout: &'l Layout,
        regs: HashMap<Reg, u32>,
        now: u64,
        words: usize,
    }

    impl Bus for Fake<'_> {
        fn read32(&mut self, r: Reg) -> u32 {
            address(r).unwrap();
            match (r.block, r.offset) {
                (Block::Gpucc, 0x1540) => 1 << 31,
                (Block::Smmu, 0x20) => 6,
                (Block::Smmu, 0x24) => a650::SMMU_IDR1,
                _ => self.regs.get(&r).copied().unwrap_or(0),
            }
        }
        fn write32(&mut self, r: Reg, value: u32) {
            address(r).unwrap();
            // The clock update bit clears itself.
            let update = r == reg(Block::Gpucc, 0x1120);
            self.regs.insert(r, if update { value & !1 } else { value });
        }
        fn mem_read(&mut self, space: Space, addr: u64) -> u32 {
            self.layout.word(space, addr).unwrap();
            0
        }
        fn mem_write(&mut self, space: Space, addr: u64, _: u32) {
            self.layout.word(space, addr).unwrap();
            self.words += 1;
        }
        fn barrier(&mut self) {}
        fn delay_us(&mut self, us: u32) {
            self.now += u64::from(us);
        }
        fn now_us(&mut self) -> u64 {
            self.now += 1;
            self.now
        }
    }

    struct NoCalls;
    impl Scm for NoCalls {
        fn call(&mut self, _: &PasCall) -> i32 {
            panic!("no secure call before the GMU runs")
        }
        fn load_segments(&mut self, _: u64, _: u32) -> bool {
            panic!("no load before the GMU runs")
        }
    }

    /// `BMLLM_GPU_FW=DIR cargo test --features gpu-start -- --ignored`, with
    /// the owner's three files (never in the repository) in DIR.
    #[test]
    #[ignore = "needs the phone's firmware files"]
    fn the_real_files_and_settings_reach_the_gmu_start() {
        let dir = std::env::var("BMLLM_GPU_FW").unwrap();
        let load = |(path, len, sha): &File| {
            let name = path.rsplit('/').next().unwrap();
            let data = std::fs::read(std::path::Path::new(&dir).join(name)).unwrap();
            assert_eq!(data.len(), *len, "{name}");
            assert_eq!(benchmark::sha256::sha256(&data), *sha, "{name}");
            data
        };
        let (gmu, sqe, zap_file) = (load(&GMU), load(&SQE), load(&ZAP));
        let zap = zap::parse(&zap_file).unwrap();
        assert_eq!((zap.load_size, zap.relocatable), (0x1000, true));
        assert!((zap.headers.len() + zap.hashes.len()) as u64 <= memory::METADATA_LEN);
        let fw = gmu_fw::parse(&gmu, &gmu_fw::A650_LAYOUT, &[]).unwrap();
        let layout = Layout::build(&mut Ram::new(), BASE, 0, fw.maps()).unwrap();
        let [mc0, sh0, acv, cn0] = rpmh::BW_ADDRS;
        let tables = Tables {
            perf: [0; a650::PERF_WORDS],
            bw: a650::bw_table([mc0, sh0, acv], cn0),
            addrs: rpmh::BW_ADDRS,
        };
        let cfg = config(&layout, &gmu, &sqe, &zap, &tables);
        let mut bus = Fake {
            layout: &layout,
            regs: HashMap::new(),
            now: 0,
            words: 0,
        };
        let failure = bringup::run(&mut bus, &mut NoCalls, &mut PasGate::new(), &cfg)
            .expect_err("there is no GMU here");
        // Everything up to the GMU's own answer was accepted and addressable.
        assert_eq!(failure.fault.step, Step::GmuStart, "{:?}", failure.fault);
        assert!(bus.words > 1000);
    }
}
