/*
 * Host program: build the words this crate should emit, using Mesa's own
 * headers (MIT), and print them as Rust constants.
 *
 * The packet order replicates Mesa src/freedreno/computerator/a6xx.cc
 * (Copyright (c) 2020 Google, Inc., MIT); see ../../MESA-NOTICE.md.
 * computerator itself needs libfreedreno_drm, so it cannot be run here; the
 * headers, field packers and header functions below are Mesa's, the call
 * order is transcribed by hand.
 *
 * Run: drivers/adreno/tests/mesa/generate.sh <mesa checkout>
 */
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

/* Float packers the generated headers call; unused by compute state. */
static inline uint32_t fui(float f) { union { float f; uint32_t u; } v = { f }; return v.u; }

#include "adreno_common.xml.h"
#include "adreno_pm4.xml.h"
#include "a6xx_enums.xml.h"
#include "a7xx_enums.xml.h"
#include "a8xx_enums.xml.h"
#include "a6xx_descriptors.xml.h"
#include "a6xx.xml.h"
#include "freedreno_pm4.h"

static uint32_t w[512];
static unsigned n;

static void put(uint32_t v) { assert(n < 512); w[n++] = v; }
static void put2(uint64_t v) { put((uint32_t)v); put((uint32_t)(v >> 32)); }
static void pkt4(uint32_t reg, unsigned cnt) { put(pm4_pkt4_hdr(reg, cnt)); }
static void pkt7(uint8_t op, unsigned cnt) { put(pm4_pkt7_hdr(op, cnt)); }
static void pair(uint32_t reg, uint32_t v) { put(reg); put(v); }

static void dump(const char *name)
{
   printf("pub const %s: &[u32] = &[\n", name);
   for (unsigned i = 0; i < n; i++)
      printf("    0x%08x,\n", w[i]);
   printf("];\n");
   n = 0;
}

static void event_ts(enum vgt_event_type evt, uint64_t addr, uint32_t seq)
{
   pkt7(CP_EVENT_WRITE, 4);
   put(CP_EVENT_WRITE_0_EVENT(evt));
   put2(addr);
   put(seq);
}

static void cache_steps_before(void)
{
   pkt7(CP_EVENT_WRITE, 1);
   put(CP_EVENT_WRITE_0_EVENT(CACHE_INVALIDATE));
   pkt7(CP_WAIT_FOR_IDLE, 0);
}

static void clear_fence(uint64_t fence)
{
   pkt7(CP_MEM_WRITE, 3);
   put2(fence);
   put(0);
   pkt7(CP_WAIT_MEM_WRITES, 0);
}

/* cs_restore_emit: fd_ncrb on A6XX merges consecutive registers. */
static void restore(void)
{
   static const uint32_t regs[][2] = {
      {REG_A6XX_SP_PERFCTR_SHADER_MASK, A6XX_SP_PERFCTR_SHADER_MASK_CS},
      {REG_A6XX_SP_NC_MODE_CNTL_2, 0},
      /* freedreno_devices.py, GPUId(650) raw_magic_regs */
      {REG_A6XX_PC_MODE_CNTL, 0x1f},
      {REG_A6XX_PC_POWER_CNTL, 2},
      {REG_A6XX_VFD_POWER_CNTL, 2},
      {REG_A6XX_TPL1_DBG_ECO_CNTL, 0x01008000},
      {REG_A6XX_GRAS_DBG_ECO_CNTL, 0},
      {REG_A6XX_SP_CHICKEN_BITS, 0x00001400},
      {REG_A6XX_SP_DBG_ECO_CNTL, 0x01000000},
      {REG_A6XX_HLSQ_DBG_ECO_CNTL, 0},
      {REG_A6XX_VPC_DBG_ECO_CNTL, 0x02000000},
      {REG_A6XX_UCHE_UNKNOWN_0E12, 0x1},
      {REG_A6XX_RB_RBP_CNTL, 0x0},
      {REG_A6XX_RB_DBG_ECO_CNTL, 0x04100000},
   };
   unsigned count = sizeof(regs) / sizeof(regs[0]);
   for (unsigned i = 0; i < count;) {
      unsigned j = i + 1;
      while (j < count && regs[j][0] == regs[j - 1][0] + 1)
         j++;
      pkt4(regs[i][0], j - i);
      for (; i < j; i++)
         put(regs[i][1]);
   }
}

struct shader {
   uint32_t half, full, stack, thrsz, early, merged;
   uint32_t constlen, instrlen, local[3], shared, pvt, per_wave;
   uint32_t wgid, localid;
   uint64_t code, pvt_base;
};

static void program_tex(const struct shader *s, uint32_t ntex, uint32_t nuav)
{
   uint32_t per_sp = 0;
   if (s->pvt)
      per_sp = (s->pvt * (128 * 2 * 16) + 0xfff) & ~0xfffu;

   pkt7(CP_CONTEXT_REG_BUNCH, (12 + (s->pvt ? 5 : 0)) * 2);
   pair(REG_A6XX_SP_MODE_CNTL,
        A6XX_SP_MODE_CNTL_CONSTANT_DEMOTION_ENABLE |
           A6XX_SP_MODE_CNTL_ISAMMODE(ISAMMODE_GL));
   pair(REG_A6XX_SP_UPDATE_CNTL,
        A6XX_SP_UPDATE_CNTL_VS_STATE | A6XX_SP_UPDATE_CNTL_HS_STATE |
           A6XX_SP_UPDATE_CNTL_DS_STATE | A6XX_SP_UPDATE_CNTL_GS_STATE |
           A6XX_SP_UPDATE_CNTL_FS_STATE | A6XX_SP_UPDATE_CNTL_CS_STATE |
           A6XX_SP_UPDATE_CNTL_GFX_UAV);
   pair(REG_A6XX_SP_CS_CONST_CONFIG,
        A6XX_SP_CS_CONST_CONFIG_CONSTLEN((s->constlen + 3) & ~3u) |
           A6XX_SP_CS_CONST_CONFIG_ENABLED);
   pair(REG_A6XX_SP_CS_CONFIG,
        A6XX_SP_CS_CONFIG_ENABLED | A6XX_SP_CS_CONFIG_NTEX(ntex) |
           A6XX_SP_CS_CONFIG_NSAMP(ntex) | A6XX_SP_CS_CONFIG_NUAV(nuav));
   pair(REG_A6XX_SP_CS_INSTR_SIZE, s->instrlen);
   pair(REG_A6XX_SP_CS_CNTL_0,
        A6XX_SP_CS_CNTL_0_HALFREGFOOTPRINT(s->half) |
           A6XX_SP_CS_CNTL_0_FULLREGFOOTPRINT(s->full) |
           A6XX_SP_CS_CNTL_0_BRANCHSTACK(s->stack) |
           A6XX_SP_CS_CNTL_0_THREADSIZE((enum a6xx_threadsize)s->thrsz) |
           (s->early ? A6XX_SP_CS_CNTL_0_EARLYPREAMBLE : 0) |
           (s->merged ? A6XX_SP_CS_CNTL_0_MERGEDREGS : 0));
   int shared = ((int)s->shared - 1) / 1024;
   shared = shared > 1 ? shared : 1;
   enum a6xx_const_ram_mode mode =
      s->constlen > 192 ? CONSTLEN_256
                        : (s->constlen > 128 ? CONSTLEN_192 : CONSTLEN_128);
   pair(REG_A6XX_SP_CS_CNTL_1,
        A6XX_SP_CS_CNTL_1_SHARED_SIZE(shared) |
           A6XX_SP_CS_CNTL_1_CONSTANTRAMMODE(mode));
   pair(REG_A6XX_SP_CS_CONST_CONFIG_0,
        A6XX_SP_CS_CONST_CONFIG_0_WGIDCONSTID(s->wgid) |
           A6XX_SP_CS_CONST_CONFIG_0_WGSIZECONSTID(0xfc) |
           A6XX_SP_CS_CONST_CONFIG_0_WGOFFSETCONSTID(0xfc) |
           A6XX_SP_CS_CONST_CONFIG_0_LOCALIDREGID(s->localid));
   pair(REG_A6XX_SP_CS_WGE_CNTL,
        A6XX_SP_CS_WGE_CNTL_LINEARLOCALIDREGID(0xfc) |
           A6XX_SP_CS_WGE_CNTL_THREADSIZE((enum a6xx_threadsize)s->thrsz));
   pair(REG_A6XX_SP_CS_BASE, (uint32_t)s->code);
   pair(REG_A6XX_SP_CS_BASE + 1, (uint32_t)(s->code >> 32));
   pair(REG_A6XX_SP_CS_INSTR_SIZE, s->instrlen);
   if (s->pvt) {
      pair(REG_A6XX_SP_CS_PVT_MEM_PARAM,
           A6XX_SP_CS_PVT_MEM_PARAM_MEMSIZEPERITEM(s->pvt));
      pair(REG_A6XX_SP_CS_PVT_MEM_BASE, (uint32_t)s->pvt_base);
      pair(REG_A6XX_SP_CS_PVT_MEM_BASE + 1, (uint32_t)(s->pvt_base >> 32));
      pair(REG_A6XX_SP_CS_PVT_MEM_SIZE,
           A6XX_SP_CS_PVT_MEM_SIZE_TOTALPVTMEMSIZE(per_sp) |
              (s->per_wave ? A6XX_SP_CS_PVT_MEM_SIZE_PERWAVEMEMLAYOUT : 0));
      pair(REG_A6XX_SP_CS_PVT_MEM_STACK_OFFSET,
           A6XX_SP_CS_PVT_MEM_STACK_OFFSET_OFFSET(per_sp));
   }

   pkt7(CP_LOAD_STATE6_FRAG, 3);
   put(CP_LOAD_STATE6_0_STATE_TYPE(ST6_SHADER) |
       CP_LOAD_STATE6_0_STATE_SRC(SS6_INDIRECT) |
       CP_LOAD_STATE6_0_STATE_BLOCK(SB6_CS_SHADER) |
       CP_LOAD_STATE6_0_NUM_UNIT(s->instrlen < 127 ? s->instrlen : 127));
   put2(s->code);
}

static void program(const struct shader *s, uint32_t nuav)
{
   program_tex(s, 0, nuav);
}

/* emit_const; regid and size are in dwords, both multiples of 4. */
static void constants(uint32_t regid, const uint32_t *dwords, uint32_t size)
{
   pkt7(CP_LOAD_STATE6_FRAG, 3 + size);
   put(CP_LOAD_STATE6_0_DST_OFF(regid / 4) |
       CP_LOAD_STATE6_0_STATE_TYPE(ST6_CONSTANTS) |
       CP_LOAD_STATE6_0_STATE_SRC(SS6_DIRECT) |
       CP_LOAD_STATE6_0_STATE_BLOCK(SB6_CS_SHADER) |
       CP_LOAD_STATE6_0_NUM_UNIT(size / 4));
   put2(0);
   for (unsigned i = 0; i < size; i++)
      put(dwords[i]);
}

static void uav_desc(uint32_t *d, uint64_t iova, uint32_t bytes)
{
   uint32_t elements = bytes / 4;
   for (unsigned i = 0; i < 16; i++)
      d[i] = 0;
   d[0] = A6XX_TEX_MEMOBJ_0_TILE_MODE(TILE6_LINEAR) |
          A6XX_TEX_MEMOBJ_0_SWAP(WZYX) |
          A6XX_TEX_MEMOBJ_0_FMT(FMT6_32_UINT) |
          A6XX_TEX_MEMOBJ_0_SWIZ_X(A6XX_TEX_X) |
          A6XX_TEX_MEMOBJ_0_SWIZ_Y(A6XX_TEX_ZERO) |
          A6XX_TEX_MEMOBJ_0_SWIZ_Z(A6XX_TEX_ZERO) |
          A6XX_TEX_MEMOBJ_0_SWIZ_W(A6XX_TEX_ONE);
   d[1] = A6XX_TEX_MEMOBJ_1_WIDTH(elements & ((1 << 15) - 1)) |
          A6XX_TEX_MEMOBJ_1_HEIGHT(elements >> 15);
   d[2] = A6XX_TEX_MEMOBJ_2_STRUCTSIZETEXELS(1) |
          A6XX_TEX_MEMOBJ_2_TYPE(A6XX_TEX_BUFFER);
   d[4] = (uint32_t)iova;
   d[5] = (uint32_t)(iova >> 32);
}

static void launch(const struct shader *s, uint32_t dims, const uint32_t *grid)
{
   pkt7(CP_SET_MARKER, 1);
   put(A6XX_CP_SET_MARKER_0_MODE(RM6_COMPUTE));

   pkt7(CP_CONTEXT_REG_BUNCH, 20);
   pair(REG_A6XX_SP_CS_NDRANGE_0,
        A6XX_SP_CS_NDRANGE_0_KERNELDIM(dims) |
           A6XX_SP_CS_NDRANGE_0_LOCALSIZEX(s->local[0] - 1) |
           A6XX_SP_CS_NDRANGE_0_LOCALSIZEY(s->local[1] - 1) |
           A6XX_SP_CS_NDRANGE_0_LOCALSIZEZ(s->local[2] - 1));
   pair(REG_A6XX_SP_CS_NDRANGE_1, s->local[0] * grid[0]);
   pair(REG_A6XX_SP_CS_NDRANGE_2, 0);
   pair(REG_A6XX_SP_CS_NDRANGE_3, s->local[1] * grid[1]);
   pair(REG_A6XX_SP_CS_NDRANGE_4, 0);
   pair(REG_A6XX_SP_CS_NDRANGE_5, s->local[2] * grid[2]);
   pair(REG_A6XX_SP_CS_NDRANGE_6, 0);
   pair(REG_A6XX_SP_CS_KERNEL_GROUP_X, 1);
   pair(REG_A6XX_SP_CS_KERNEL_GROUP_Y, 1);
   pair(REG_A6XX_SP_CS_KERNEL_GROUP_Z, 1);

   pkt7(CP_EXEC_CS, 4);
   put(0);
   put(CP_EXEC_CS_1_NGROUPS_X(grid[0]));
   put(CP_EXEC_CS_2_NGROUPS_Y(grid[1]));
   put(CP_EXEC_CS_3_NGROUPS_Z(grid[2]));
   pkt7(CP_WAIT_FOR_IDLE, 0);
}

static void cache_flush(uint64_t fence)
{
   event_ts(RB_DONE_TS, fence, 1);
   pkt7(CP_WAIT_REG_MEM, 6);
   put(CP_WAIT_REG_MEM_0_FUNCTION(WRITE_EQ) |
       CP_WAIT_REG_MEM_0_POLL(POLL_MEMORY));
   put2(fence);
   put(CP_WAIT_REG_MEM_3_REF(1));
   put(CP_WAIT_REG_MEM_4_MASK(~0u));
   put(CP_WAIT_REG_MEM_5_DELAY_LOOP_CYCLES(16));
   event_ts(CACHE_FLUSH_TS, fence, 2);
   pkt7(CP_WAIT_MEM_GTE, 4);
   put(0);
   put2(fence);
   put(CP_WAIT_MEM_GTE_3_REF(2));
}

/* Integer add, constants only: three addresses and a length. */
static void add_constants(void)
{
   const struct shader s = {
      .half = 0, .full = 2, .stack = 0, .thrsz = THREAD128, .merged = 1,
      .constlen = 8, .instrlen = 1, .local = {64, 1, 1},
      .wgid = 0xc0, .localid = 0x00, .code = 0x1000100000ull,
   };
   const uint32_t grid[3] = {16, 1, 1}; /* 1000 elements */
   const uint64_t a = 0x1000200000ull, b = 0x1000300000ull,
                  c = 0x1000400040ull, fence = 0x1000500000ull;
   /* c0..c3: two immediates, then patched addresses and length. */
   const uint32_t imm[12] = {
      (uint32_t)a, (uint32_t)(a >> 32), (uint32_t)b, (uint32_t)(b >> 32),
      (uint32_t)c, (uint32_t)(c >> 32), 1000, 0,
      0x11111111, 0x22222222, 0, 0,
   };

   cache_steps_before();
   clear_fence(fence);
   restore();
   program(&s, 0);
   constants(0, imm, 12);
   launch(&s, 1, grid);
   cache_flush(fence);
   dump("ADD_CONSTANTS");
}

/* Two UAVs, one UBO, private memory, a 3D grid and immediates at c4. */
static void full_bindings(void)
{
   const struct shader s = {
      .half = 3, .full = 5, .stack = 2, .thrsz = THREAD64, .early = 1,
      .merged = 1, .constlen = 130, .instrlen = 200, .local = {8, 4, 2},
      .shared = 4096, .pvt = 1024, .per_wave = 1, .wgid = 0xc0,
      .localid = 0x01, .code = 0x1000100000ull, .pvt_base = 0x1001000000ull,
   };
   const uint32_t grid[3] = {2, 3, 4};
   const uint64_t a = 0x1000200000ull, b = 0x1000300000ull,
                  u = 0x1000600040ull, table = 0x1000700000ull,
                  fence = 0x1000500000ull;
   const uint32_t imm[8] = {1, 2, 3, 4, 5, 0, 0, 0};
   const uint32_t num_wg[4] = {2, 3, 4, 0};

   clear_fence(fence);
   restore();
   program(&s, 2);
   constants(16, imm, 8);
   constants(40, num_wg, 4);

   pkt7(CP_LOAD_STATE6_FRAG, 3);
   put(CP_LOAD_STATE6_0_STATE_TYPE(ST6_UAV) |
       CP_LOAD_STATE6_0_STATE_SRC(SS6_INDIRECT) |
       CP_LOAD_STATE6_0_STATE_BLOCK(SB6_CS_SHADER) |
       CP_LOAD_STATE6_0_NUM_UNIT(2));
   put2(table);
   pkt7(CP_CONTEXT_REG_BUNCH, 6);
   pair(REG_A6XX_SP_CS_UAV_BASE, (uint32_t)table);
   pair(REG_A6XX_SP_CS_UAV_BASE + 1, (uint32_t)(table >> 32));
   pair(REG_A6XX_SP_CS_USIZE, 2);

   pkt7(CP_LOAD_STATE6_FRAG, 5);
   put(CP_LOAD_STATE6_0_DST_OFF(0) | CP_LOAD_STATE6_0_STATE_TYPE(ST6_UBO) |
       CP_LOAD_STATE6_0_STATE_SRC(SS6_DIRECT) |
       CP_LOAD_STATE6_0_STATE_BLOCK(SB6_CS_SHADER) |
       CP_LOAD_STATE6_0_NUM_UNIT(1));
   put2(0);
   put(A6XX_UBO_0_BASE_LO((uint32_t)u));
   put(A6XX_UBO_1_BASE_HI((uint32_t)(u >> 32)) | A6XX_UBO_1_SIZE(5));

   launch(&s, 3, grid);
   cache_flush(fence);
   dump("FULL_BINDINGS");

   uav_desc(&w[0], a, 4000);
   uav_desc(&w[16], b, 0x200004);
   n = 32;
   dump("FULL_BINDINGS_TABLE");
}

/* fdl6_buffer_view_init (fd6_view.cc) for R32G32B32A32_UINT: the format's
 * own swizzle is the identity. */
static void texel_desc(uint32_t *d, uint64_t iova, uint32_t bytes)
{
   uint32_t elements = bytes / 16;
   for (unsigned i = 0; i < 16; i++)
      d[i] = 0;
   d[0] = A6XX_TEX_MEMOBJ_0_TILE_MODE(TILE6_LINEAR) |
          A6XX_TEX_MEMOBJ_0_SWAP(WZYX) |
          A6XX_TEX_MEMOBJ_0_FMT(FMT6_32_32_32_32_UINT) |
          A6XX_TEX_MEMOBJ_0_SWIZ_X(A6XX_TEX_X) |
          A6XX_TEX_MEMOBJ_0_SWIZ_Y(A6XX_TEX_Y) |
          A6XX_TEX_MEMOBJ_0_SWIZ_Z(A6XX_TEX_Z) |
          A6XX_TEX_MEMOBJ_0_SWIZ_W(A6XX_TEX_W);
   d[1] = A6XX_TEX_MEMOBJ_1_WIDTH(elements & ((1 << 15) - 1)) |
          A6XX_TEX_MEMOBJ_1_HEIGHT(elements >> 15);
   d[2] = A6XX_TEX_MEMOBJ_2_STRUCTSIZETEXELS(1) |
          A6XX_TEX_MEMOBJ_2_TYPE(A6XX_TEX_BUFFER);
   d[4] = (uint32_t)iova;
   d[5] = (uint32_t)(iova >> 32);
}

/* The add's shape with its two inputs as texel buffers. The texture state is
 * fd6_texture.cc build_texture_state (registers, samplers, descriptors),
 * loaded after the constants. */
static void texel_bindings(void)
{
   const struct shader s = {
      .half = 0, .full = 2, .stack = 0, .thrsz = THREAD128, .merged = 1,
      .constlen = 8, .instrlen = 1, .local = {64, 1, 1},
      .wgid = 0xc0, .localid = 0x00, .code = 0x1000100000ull,
   };
   const uint32_t grid[3] = {16, 1, 1};
   const uint64_t a = 0x1000200000ull, b = 0x1000300040ull,
                  c = 0x1000400040ull, table = 0x1000700000ull,
                  fence = 0x1000500000ull;
   const uint64_t samplers = table + 2 * 16 * 4;
   const uint32_t imm[4] = {(uint32_t)c, (uint32_t)(c >> 32), 0, 0};

   cache_steps_before();
   clear_fence(fence);
   restore();
   program_tex(&s, 2, 0);
   constants(0, imm, 4);

   pkt7(CP_CONTEXT_REG_BUNCH, 10);
   pair(REG_A6XX_SP_CS_SAMPLER_BASE, (uint32_t)samplers);
   pair(REG_A6XX_SP_CS_SAMPLER_BASE + 1, (uint32_t)(samplers >> 32));
   pair(REG_A6XX_SP_CS_TEXMEMOBJ_BASE, (uint32_t)table);
   pair(REG_A6XX_SP_CS_TEXMEMOBJ_BASE + 1, (uint32_t)(table >> 32));
   pair(REG_A6XX_SP_CS_TSIZE, 2);
   pkt7(CP_LOAD_STATE6_FRAG, 3);
   put(CP_LOAD_STATE6_0_STATE_TYPE(ST6_SHADER) |
       CP_LOAD_STATE6_0_STATE_SRC(SS6_INDIRECT) |
       CP_LOAD_STATE6_0_STATE_BLOCK(SB6_CS_TEX) |
       CP_LOAD_STATE6_0_NUM_UNIT(2));
   put2(samplers);
   pkt7(CP_LOAD_STATE6_FRAG, 3);
   put(CP_LOAD_STATE6_0_STATE_TYPE(ST6_CONSTANTS) |
       CP_LOAD_STATE6_0_STATE_SRC(SS6_INDIRECT) |
       CP_LOAD_STATE6_0_STATE_BLOCK(SB6_CS_TEX) |
       CP_LOAD_STATE6_0_NUM_UNIT(2));
   put2(table);

   launch(&s, 1, grid);
   cache_flush(fence);
   dump("TEXEL_BINDINGS");

   texel_desc(&w[0], a, 4000);
   texel_desc(&w[16], b, 0x200010);
   for (unsigned i = 32; i < 40; i++)
      w[i] = 0;
   n = 40;
   dump("TEXEL_BINDINGS_TABLE");
}

int main(void)
{
   printf("// Generated by generate.sh from expected.c. Do not edit.\n"
          "// Mesa fec8830e9c94b1d67f3d8469467d5529fb2978cd (MIT).\n\n");

   static const uint32_t t4[][2] = {
      {0x0e12, 1}, {0x807, 1}, {0x830, 2}, {0x9804, 2}, {0xa9b0, 2},
      {0xbb08, 1}, {0xffff, 0x7e}, {1, 3},
   };
   for (unsigned i = 0; i < sizeof(t4) / sizeof(t4[0]); i++) {
      put(t4[i][0]);
      put(t4[i][1]);
      put(pm4_pkt4_hdr(t4[i][0], t4[i][1]));
   }
   dump("TYPE4_HEADERS");

   for (unsigned op = 0; op < 128; op++) {
      put(pm4_pkt7_hdr(op, op));
      put(pm4_pkt7_hdr(op, 0x3fff - op));
   }
   dump("TYPE7_HEADERS");

   add_constants();
   full_bindings();
   texel_bindings();
   return 0;
}
