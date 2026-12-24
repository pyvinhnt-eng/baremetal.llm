//! One compute dispatch as a PM4 stream, in the order of Mesa
//! `computerator/a6xx.cc` (A6XX path).
//!
//! Additions to that order, all documented in `docs/phase26/NATIVE-GPU.md`:
//! an optional cache invalidate and wait-for-idle in front, a clear of the
//! fence word, and the fence values 1 and 2.

use crate::addr::DeviceAddr;
use crate::descriptor::{self, SAMPLER_DWORDS, TEX_DWORDS, UAV_ALIGN, UAV_DWORDS};
use crate::pm4::{event, op, Pm4Error, StateType, Stream, RM6_COMPUTE};
use crate::registers::{self as regs, reg, CsCntl0};

/// Most buffer bindings one shader may have.
pub const MAX_BINDINGS: usize = 16;
/// Most texel buffers one shader may have.
pub const MAX_TEXELS: usize = 4;
/// Words of the descriptor table a shader with `n` texel buffers and no
/// storage buffer needs: `n` descriptors, then `n` samplers.
pub const fn texel_table_words(n: usize) -> usize {
    n * (TEX_DWORDS + SAMPLER_DWORDS)
}
/// Most words of one push block (128 bytes).
pub const MAX_PUSH_DWORDS: usize = 32;
/// Push words, addresses, length and group count patches.
const MAX_PATCHES: usize = MAX_PUSH_DWORDS + 2 * MAX_BINDINGS + 4;
/// Bytes in one unit of `SP_CS_INSTR_SIZE` (16 instructions of 8 bytes).
pub const INSTR_UNIT_BYTES: u64 = 128;
/// Fence value after the render backend is done.
pub const FENCE_RB_DONE: u32 = 1;
/// Fence value after the cache flush: the dispatch is complete.
pub const FENCE_COMPLETE: u32 = 2;

/// How the shader reaches one buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingKind {
    /// Uniform buffer; the index is the ordinal among uniform bindings.
    Ubo,
    /// Storage buffer; the index is the ordinal among storage bindings.
    Uav,
    /// The 64-bit address is written at this dword of the constant file.
    ConstAddr { dword: u16 },
    /// Read-only texel buffer of `uint4`; the index (texture slot) is the
    /// ordinal among texel bindings.
    Texel,
}

/// What the offline compiler knows about one shader.
#[derive(Clone, Copy, Debug)]
pub struct ShaderMetadata<'a> {
    /// Full registers used (highest index + 1).
    pub full_regs: u32,
    /// Half registers used (highest index + 1).
    pub half_regs: u32,
    pub branchstack: u32,
    pub merged_regs: bool,
    pub early_preamble: bool,
    /// Waves of 128 fibers.
    pub thread128: bool,
    /// Constant file length, vec4.
    pub constlen: u32,
    /// Shader length in units of 16 instructions.
    pub instrlen: u32,
    /// Workgroup size, each 1..=1024.
    pub local_size: [u32; 3],
    /// Shared memory of one workgroup, bytes.
    pub shared_bytes: u32,
    /// Private memory per fiber, bytes; 0 when the shader does not spill.
    pub private_bytes_per_fiber: u32,
    pub private_per_wave: bool,
    /// Register that receives the workgroup id.
    pub workgroup_id_reg: Option<u8>,
    /// Register that receives the local invocation id.
    pub local_id_reg: Option<u8>,
    /// First vec4 of the immediates in the constant file.
    pub imm_base_vec4: u32,
    pub immediates: &'a [u32],
    /// Constant dword that receives the element count.
    pub length_const: Option<u16>,
    /// First of three constant dwords that receive the group counts.
    pub num_groups_const: Option<u16>,
    /// First constant dword of the push block, `None` without one.
    pub push_const: Option<u16>,
    pub bindings: &'a [BindingKind],
}

/// A range of GPU memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buffer {
    pub addr: DeviceAddr,
    pub size_bytes: u32,
}

/// How much work to launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grid {
    /// Workgroup counts and the number of dimensions (1..=3).
    Groups { counts: [u32; 3], dims: u32 },
    /// A one-dimensional element count, which need not be a multiple of the
    /// workgroup size. The shader must then bound itself by `length_const`.
    Elements(u32),
}

/// Where the descriptors are written: the storage buffers', then the texel
/// buffers', then the samplers of the texel buffers.
#[derive(Debug)]
pub struct UavTable<'a> {
    /// CPU mapping of the table.
    pub words: &'a mut [u32],
    /// The same memory as the GPU sees it.
    pub addr: DeviceAddr,
}

/// Everything one dispatch needs.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub shader: ShaderMetadata<'a>,
    /// The uploaded shader instructions.
    pub code: Buffer,
    /// One per binding, in the same order.
    pub buffers: &'a [Buffer],
    /// The push block, written from `push_const` on: at most
    /// [`MAX_PUSH_DWORDS`] words of any value. The two words of each
    /// [`BindingKind::ConstAddr`] inside it must be zero here; they are filled
    /// from the range-checked buffer of that binding.
    pub push: &'a [u32],
    pub grid: Grid,
    /// Private memory, needed when the shader spills.
    pub private: Option<Buffer>,
    /// A word of GPU memory used only by this stream.
    pub fence: DeviceAddr,
    /// Invalidate caches and wait for idle first; needed when the CPU or
    /// another engine wrote the inputs.
    pub invalidate_before: bool,
}

/// What was emitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dispatch {
    /// Zero work: nothing was written.
    Empty,
    /// A stream of `dwords` words launching `groups` workgroups.
    Launched { dwords: usize, groups: [u32; 3] },
}

/// Why a dispatch was refused. Nothing is left in the stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchError {
    /// Encoding failed: stream full, or a field or address out of range.
    Pm4(Pm4Error),
    /// Buffer count differs from the binding count, or there are too many.
    Bindings,
    /// Grid dimensions or counts are not usable.
    Grid,
    /// The length is not a multiple of the workgroup size and the shader has
    /// no length constant, or a length constant cannot be filled.
    LengthConstant,
    /// A patched constant is outside `constlen`, two patches collide, or the
    /// push block does not match the shader.
    Constants,
    /// Shader code buffer is misaligned or shorter than `instrlen`.
    Code,
    /// The shader spills and the private buffer is missing or too small.
    PrivateMemory,
    /// The descriptor table is missing, too small or misaligned.
    Table,
}

impl From<Pm4Error> for DispatchError {
    fn from(e: Pm4Error) -> Self {
        DispatchError::Pm4(e)
    }
}

/// Constant dwords written over the immediates.
struct Patches {
    list: [(u32, u32); MAX_PATCHES],
    len: usize,
    limit: u32,
}

impl Patches {
    fn add(&mut self, dword: u32, value: u32) -> Result<(), DispatchError> {
        if dword >= self.limit || self.get(dword).is_some() {
            return Err(DispatchError::Constants);
        }
        let slot = self
            .list
            .get_mut(self.len)
            .ok_or(DispatchError::Constants)?;
        *slot = (dword, value);
        self.len += 1;
        Ok(())
    }

    fn get(&self, dword: u32) -> Option<u32> {
        self.list
            .iter()
            .take(self.len)
            .find(|p| p.0 == dword)
            .map(|p| p.1)
    }

    fn touches(&self, vec4: u32) -> bool {
        self.list.iter().take(self.len).any(|p| p.0 / 4 == vec4)
    }
}

/// The push block as constant patches, leaving the address words to the
/// bindings.
fn add_push(
    patches: &mut Patches,
    m: &ShaderMetadata<'_>,
    push: &[u32],
) -> Result<(), DispatchError> {
    let base = match m.push_const {
        None if push.is_empty() => return Ok(()),
        Some(base) if !push.is_empty() && push.len() <= MAX_PUSH_DWORDS => u32::from(base),
        _ => return Err(DispatchError::Constants),
    };
    for (dword, &word) in (base..).zip(push) {
        let is_address = m.bindings.iter().any(|b| {
            matches!(*b, BindingKind::ConstAddr { dword: d }
                if dword == u32::from(d) || dword == u32::from(d) + 1)
        });
        if !is_address {
            patches.add(dword, word)?;
        } else if word != 0 {
            return Err(DispatchError::Constants);
        }
    }
    Ok(())
}

/// Group counts, or `None` for zero work.
fn groups(req: &Request<'_>) -> Result<Option<([u32; 3], u32)>, DispatchError> {
    let local = req.shader.local_size;
    if local.iter().any(|&l| !(1..=1024).contains(&l)) {
        return Err(DispatchError::Grid);
    }
    let (counts, dims) = match req.grid {
        Grid::Groups { counts, dims } => {
            if req.shader.length_const.is_some() {
                return Err(DispatchError::LengthConstant);
            }
            (counts, dims)
        }
        Grid::Elements(n) => {
            let [lx, ly, lz] = local;
            if ly != 1 || lz != 1 {
                return Err(DispatchError::Grid);
            }
            if !n.is_multiple_of(lx) && req.shader.length_const.is_none() {
                return Err(DispatchError::LengthConstant);
            }
            ([n.div_ceil(lx), 1, 1], 1)
        }
    };
    if !(1..=3).contains(&dims) {
        return Err(DispatchError::Grid);
    }
    if counts.contains(&0) {
        return Ok(None);
    }
    for (l, c) in local.iter().zip(counts) {
        l.checked_mul(c).ok_or(DispatchError::Grid)?;
    }
    Ok(Some((counts, dims)))
}

/// Append the stream for `req` to `out`.
///
/// On error the stream is left as it was.
pub fn emit(
    out: &mut Stream<'_>,
    req: &Request<'_>,
    table: Option<UavTable<'_>>,
) -> Result<Dispatch, DispatchError> {
    let start = out.len();
    let r = emit_inner(out, req, table);
    if r.is_err() {
        out.truncate(start);
    }
    r.map(|g| match g {
        None => Dispatch::Empty,
        Some(groups) => Dispatch::Launched {
            dwords: out.len() - start,
            groups,
        },
    })
}

fn emit_inner(
    out: &mut Stream<'_>,
    req: &Request<'_>,
    table: Option<UavTable<'_>>,
) -> Result<Option<[u32; 3]>, DispatchError> {
    let m = &req.shader;
    if m.bindings.len() != req.buffers.len() || m.bindings.len() > MAX_BINDINGS {
        return Err(DispatchError::Bindings);
    }
    let Some((counts, dims)) = groups(req)? else {
        return Ok(None);
    };
    // Keeps `imm_base_vec4 * 4` in range. `constlen` is checked below.
    if m.imm_base_vec4 > regs::MAX_CONSTLEN {
        return Err(DispatchError::Constants);
    }
    if !req.fence.valid(4, 4) {
        return Err(Pm4Error::Address.into());
    }
    if m.instrlen == 0
        || m.instrlen > 0x0fff_ffff
        || !req.code.addr.valid(u64::from(req.code.size_bytes), 32)
        || u64::from(req.code.size_bytes) < u64::from(m.instrlen) * INSTR_UNIT_BYTES
    {
        return Err(DispatchError::Code);
    }

    let nuav = m
        .bindings
        .iter()
        .filter(|b| matches!(b, BindingKind::Uav))
        .count() as u32;
    let cntl0 = CsCntl0 {
        half_regs: m.half_regs,
        full_regs: m.full_regs,
        branchstack: m.branchstack,
        thread128: m.thread128,
        early_preamble: m.early_preamble,
        merged_regs: m.merged_regs,
    }
    .encode()?;
    let cntl1 = regs::cs_cntl1(m.shared_bytes, m.constlen)?;
    let const_config = regs::cs_const_config(m.constlen)?;
    let ntex = m
        .bindings
        .iter()
        .filter(|b| matches!(b, BindingKind::Texel))
        .count();
    if ntex > MAX_TEXELS {
        return Err(DispatchError::Bindings);
    }
    let config = regs::cs_config(ntex as u32, nuav)?;
    let ndrange0 = regs::cs_ndrange0(dims, m.local_size)?;

    let pvt = if m.private_bytes_per_fiber == 0 {
        None
    } else {
        let p = regs::pvt_mem(m.private_bytes_per_fiber, m.private_per_wave)?;
        let buf = req.private.ok_or(DispatchError::PrivateMemory)?;
        if u64::from(buf.size_bytes) < p.total_bytes || !buf.addr.valid(p.total_bytes, 32) {
            return Err(DispatchError::PrivateMemory);
        }
        Some((p, buf.addr))
    };

    // Constants patched over the immediates: addresses, length, group counts.
    let mut patches = Patches {
        list: [(0, 0); MAX_PATCHES],
        len: 0,
        limit: m.constlen * 4,
    };
    for (kind, buf) in m.bindings.iter().zip(req.buffers) {
        match *kind {
            BindingKind::ConstAddr { dword } => {
                if buf.size_bytes == 0 || !buf.addr.valid(u64::from(buf.size_bytes), 4) {
                    return Err(Pm4Error::Address.into());
                }
                patches.add(u32::from(dword), buf.addr.lo())?;
                patches.add(u32::from(dword) + 1, buf.addr.hi())?;
            }
            BindingKind::Ubo => {
                descriptor::ubo(buf.addr, buf.size_bytes)?;
            }
            BindingKind::Uav => {
                descriptor::uav(buf.addr, buf.size_bytes)?;
            }
            BindingKind::Texel => {
                descriptor::texel(buf.addr, buf.size_bytes)?;
            }
        }
    }
    add_push(&mut patches, m, req.push)?;
    if let Some(d) = m.length_const {
        let Grid::Elements(n) = req.grid else {
            return Err(DispatchError::LengthConstant);
        };
        patches.add(u32::from(d), n)?;
    }
    if let Some(d) = m.num_groups_const {
        for (i, c) in (0u32..).zip(counts) {
            patches.add(u32::from(d) + i, c)?;
        }
    }

    // Descriptors, in binding order: storage buffers, texel buffers, samplers.
    let table_addr = if nuav == 0 && ntex == 0 {
        None
    } else {
        let t = table.ok_or(DispatchError::Table)?;
        let uav_words = nuav as usize * UAV_DWORDS;
        let len = uav_words + texel_table_words(ntex);
        let words = t.words.get_mut(..len).ok_or(DispatchError::Table)?;
        if !t.addr.valid(len as u64 * 4, UAV_ALIGN) {
            return Err(DispatchError::Table);
        }
        let of = |kind: BindingKind| {
            m.bindings
                .iter()
                .zip(req.buffers)
                .filter(move |(k, _)| **k == kind)
                .map(|(_, buf)| buf)
        };
        let (uavs, texels) = words.split_at_mut(uav_words);
        for (slot, buf) in uavs.chunks_exact_mut(UAV_DWORDS).zip(of(BindingKind::Uav)) {
            slot.copy_from_slice(&descriptor::uav(buf.addr, buf.size_bytes)?);
        }
        // The samplers stay zero, as Mesa's dummy sampler.
        texels.fill(0);
        for (slot, buf) in texels
            .chunks_exact_mut(TEX_DWORDS)
            .zip(of(BindingKind::Texel))
        {
            slot.copy_from_slice(&descriptor::texel(buf.addr, buf.size_bytes)?);
        }
        Some(t.addr)
    };

    if req.invalidate_before {
        out.event(event::CACHE_INVALIDATE)?;
        out.wait_for_idle()?;
    }
    out.mem_write(req.fence, &[0])?;
    out.wait_mem_writes()?;

    // Restore: non-context registers, one type4 packet per consecutive run.
    out.regs(reg::SP_PERFCTR_SHADER_MASK, &[regs::PERFCTR_MASK_CS])?;
    out.regs(reg::SP_NC_MODE_CNTL_2, &[0])?;
    emit_reg_runs(out, &regs::A650_MAGIC)?;

    emit_program(
        out,
        m,
        req.code.addr,
        &[
            (reg::SP_MODE_CNTL, regs::SP_MODE_CNTL_COMPUTE),
            (reg::SP_UPDATE_CNTL, regs::SP_UPDATE_CNTL_ALL),
            (reg::SP_CS_CONST_CONFIG, const_config),
            (reg::SP_CS_CONFIG, config),
            (reg::SP_CS_INSTR_SIZE, m.instrlen),
            (reg::SP_CS_CNTL_0, cntl0),
            (reg::SP_CS_CNTL_1, cntl1),
        ],
        pvt,
    )?;
    out.load_state_indirect(
        StateType::Shader,
        0,
        m.instrlen.min(regs::A650_INSTR_CACHE),
        req.code.addr,
    )?;

    emit_constants(out, m, &patches)?;

    if let (Some(addr), true) = (table_addr, ntex != 0) {
        // Mesa `fd6_texture.cc` `build_texture_state`: the three registers,
        // then the samplers, then the texture descriptors.
        let textures = DeviceAddr(addr.get() + u64::from(nuav) * (UAV_DWORDS as u64) * 4);
        let samplers = DeviceAddr(textures.get() + (ntex * TEX_DWORDS) as u64 * 4);
        out.pkt7(
            op::CONTEXT_REG_BUNCH,
            &[
                reg::SP_CS_SAMPLER_BASE,
                samplers.lo(),
                reg::SP_CS_SAMPLER_BASE + 1,
                samplers.hi(),
                reg::SP_CS_TEXMEMOBJ_BASE,
                textures.lo(),
                reg::SP_CS_TEXMEMOBJ_BASE + 1,
                textures.hi(),
                reg::SP_CS_TSIZE,
                ntex as u32,
            ],
        )?;
        out.load_texture_state(StateType::Shader, ntex as u32, samplers)?;
        out.load_texture_state(StateType::Constants, ntex as u32, textures)?;
    }

    if let (Some(addr), true) = (table_addr, nuav != 0) {
        out.load_state_indirect(StateType::Uav, 0, nuav, addr)?;
        out.pkt7(
            op::CONTEXT_REG_BUNCH,
            &[
                reg::SP_CS_UAV_BASE,
                addr.lo(),
                reg::SP_CS_UAV_BASE + 1,
                addr.hi(),
                reg::SP_CS_USIZE,
                nuav,
            ],
        )?;
    }

    let ubos = m
        .bindings
        .iter()
        .zip(req.buffers)
        .filter(|(k, _)| matches!(k, BindingKind::Ubo));
    for (index, (_, buf)) in (0u32..).zip(ubos) {
        let d = descriptor::ubo(buf.addr, buf.size_bytes)?;
        out.load_state_direct(StateType::Ubo, index, 1, 2, |i| d[i & 1])?;
    }

    out.set_marker(RM6_COMPUTE)?;
    let [lx, ly, lz] = m.local_size;
    let [gx, gy, gz] = counts;
    let grid_regs = [ndrange0, lx * gx, 0, ly * gy, 0, lz * gz, 0];
    out.pkt7_with(op::CONTEXT_REG_BUNCH, 20, |i| {
        let n = i / 2;
        let r = if n < 7 {
            reg::SP_CS_NDRANGE_0 + n as u32
        } else {
            reg::SP_CS_KERNEL_GROUP_X + (n - 7) as u32
        };
        if i % 2 == 0 {
            r
        } else {
            grid_regs.get(n).copied().unwrap_or(1)
        }
    })?;
    out.exec_cs(counts)?;
    out.wait_for_idle()?;

    out.event_timestamp(event::RB_DONE_TS, req.fence, FENCE_RB_DONE, false)?;
    out.wait_mem_eq(req.fence, FENCE_RB_DONE, !0, 16)?;
    out.event_timestamp(event::CACHE_FLUSH_TS, req.fence, FENCE_COMPLETE, false)?;
    out.wait_mem_gte(req.fence, FENCE_COMPLETE)?;
    Ok(Some(counts))
}

/// Register list as type4 packets, merging consecutive offsets (Mesa's
/// `fd_ncrb` on A6XX).
fn emit_reg_runs(out: &mut Stream<'_>, list: &[(u32, u32)]) -> Result<(), Pm4Error> {
    let mut rest = list;
    while let Some(&(first, _)) = rest.first() {
        let n = (0u32..)
            .zip(rest)
            .take_while(|(i, r)| r.0 == first + i)
            .count();
        let (run, tail) = rest.split_at(n);
        let mut values = [0u32; 16];
        let slot = values.get_mut(..n).ok_or(Pm4Error::Count)?;
        for (v, r) in slot.iter_mut().zip(run) {
            *v = r.1;
        }
        out.regs(first, slot)?;
        rest = tail;
    }
    Ok(())
}

/// The `CP_CONTEXT_REG_BUNCH` with the shader's registers.
fn emit_program(
    out: &mut Stream<'_>,
    m: &ShaderMetadata<'_>,
    code: DeviceAddr,
    head: &[(u32, u32); 7],
    pvt: Option<(regs::PvtMem, DeviceAddr)>,
) -> Result<(), Pm4Error> {
    let mut pairs = [(0u32, 0u32); 20];
    let mut n = 0;
    let mut push = |r: u32, v: u32| {
        if let Some(p) = pairs.get_mut(n) {
            *p = (r, v);
            n += 1;
        }
    };
    for &(r, v) in head {
        push(r, v);
    }
    let wg = m.workgroup_id_reg.unwrap_or(regs::INVALID_REGID);
    let local = m.local_id_reg.unwrap_or(regs::INVALID_REGID);
    push(reg::SP_CS_CONST_CONFIG_0, regs::cs_const_config0(wg, local));
    push(reg::SP_CS_WGE_CNTL, regs::cs_wge_cntl(m.thread128));
    push(reg::SP_CS_BASE, code.lo());
    push(reg::SP_CS_BASE + 1, code.hi());
    push(reg::SP_CS_INSTR_SIZE, m.instrlen);
    if let Some((p, base)) = pvt {
        push(reg::SP_CS_PVT_MEM_PARAM, p.param);
        push(reg::SP_CS_PVT_MEM_BASE, base.lo());
        push(reg::SP_CS_PVT_MEM_BASE + 1, base.hi());
        push(reg::SP_CS_PVT_MEM_SIZE, p.size);
        push(reg::SP_CS_PVT_MEM_STACK_OFFSET, p.stack_offset);
    }
    let used = pairs.get(..n).unwrap_or(&[]);
    out.pkt7_with(op::CONTEXT_REG_BUNCH, used.len() * 2, |i| {
        let (r, v) = used.get(i / 2).copied().unwrap_or((0, 0));
        if i % 2 == 0 {
            r
        } else {
            v
        }
    })
}

/// Immediates and patches as `CP_LOAD_STATE6_FRAG` packets, one per run of
/// used vec4s, truncated to `constlen`.
fn emit_constants(
    out: &mut Stream<'_>,
    m: &ShaderMetadata<'_>,
    patches: &Patches,
) -> Result<(), DispatchError> {
    let imm_vec4s =
        u32::try_from(m.immediates.len().div_ceil(4)).map_err(|_| DispatchError::Constants)?;
    let imm_end = m
        .imm_base_vec4
        .checked_add(imm_vec4s)
        .ok_or(DispatchError::Constants)?;
    let used = |v: u32| (v >= m.imm_base_vec4 && v < imm_end) || patches.touches(v);
    let value = |d: u32| {
        patches.get(d).unwrap_or_else(|| {
            d.checked_sub(m.imm_base_vec4 * 4)
                .and_then(|i| m.immediates.get(i as usize))
                .copied()
                .unwrap_or(0)
        })
    };
    let mut v = 0;
    while v < m.constlen {
        if !used(v) {
            v += 1;
            continue;
        }
        let mut end = v + 1;
        while end < m.constlen && used(end) {
            end += 1;
        }
        let count = (end - v) as usize * 4;
        out.load_state_direct(StateType::Constants, v, end - v, count, |i| {
            value(v * 4 + i as u32)
        })?;
        v = end;
    }
    Ok(())
}
