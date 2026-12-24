/*
 * SPDX-License-Identifier: Apache-2.0
 *
 * Offline SPIR-V -> NIR -> ir3 -> Adreno 650 compute compiler harness.
 * Host build tool only: it links Mesa (MIT) and is never part of a runtime.
 *
 * Usage: adreno-offline <in.spv> <out.code> <out.meta.json>
 *
 * Kernel ABI (fixed by this harness):
 *  - the only resource is one push_constant block, placed in the constant
 *    file; buffers are 64-bit global addresses inside it (buffer_reference);
 *  - the one exception: uniform usamplerBuffer at set 0, bindings 0..n-1,
 *    read with texelFetch (isam); the metadata lists their names;
 *  - no other descriptors, UBOs, SSBO slots or driver params.
 * A shader that needs anything else is a hard error here.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "compiler/glsl_types.h"
#include "compiler/nir/nir.h"
#include "compiler/nir/nir_builder.h"
#include "compiler/spirv/nir_spirv.h"
#include "common/freedreno_dev_info.h"
#include "ir3/ir3_compiler.h"
#include "ir3/ir3_nir.h"
#include "ir3/ir3_shader.h"

#define GPU_ID 650

#define CHECK(c, msg)                                                          \
   do {                                                                        \
      if (!(c)) {                                                              \
         fprintf(stderr, "adreno-offline: %s\n", msg);                         \
         exit(1);                                                              \
      }                                                                        \
   } while (0)

struct field {
   char name[32];
   unsigned offset, size;
};

static void
shared_type_info(const struct glsl_type *type, unsigned *size, unsigned *align)
{
   unsigned comp = glsl_type_is_boolean(type) ? 4 : glsl_get_bit_size(type) / 8;
   *size = comp * glsl_get_vector_elements(type);
   *align = comp;
}

/* push_constant block members, from the SPIR-V types (not from a manifest). */
static unsigned
reflect_push(nir_shader *nir, struct field *f, unsigned max, unsigned *bytes)
{
   unsigned n = 0;
   *bytes = 0;
   nir_foreach_variable_with_modes (var, nir, nir_var_mem_push_const) {
      const struct glsl_type *t = var->type;
      CHECK(glsl_type_is_struct_or_ifc(t), "push block is not a struct");
      for (unsigned i = 0; i < glsl_get_length(t); i++) {
         const struct glsl_type *ft = glsl_get_struct_field(t, i);
         CHECK(n < max, "too many push members");
         CHECK(glsl_type_is_scalar(ft), "push member is not a scalar");
         int off = glsl_get_struct_field_offset(t, i);
         CHECK(off >= 0, "push member without offset");
         snprintf(f[n].name, sizeof(f[n].name), "%s", glsl_get_struct_elem_name(t, i));
         f[n].offset = off;
         f[n].size = glsl_get_bit_size(ft) / 8;
         if (f[n].offset + f[n].size > *bytes)
            *bytes = f[n].offset + f[n].size;
         n++;
      }
   }
   return n;
}

static bool
lower_push(nir_builder *b, nir_intrinsic_instr *intr, void *data)
{
   if (intr->intrinsic != nir_intrinsic_load_push_constant)
      return false;

   unsigned const_base_dw = *(unsigned *)data;
   CHECK(intr->def.bit_size == 32, "push load is not 32-bit");
   CHECK(nir_intrinsic_base(intr) % 4 == 0, "unaligned push base");

   b->cursor = nir_before_instr(&intr->instr);
   nir_def *load = nir_load_const_ir3(
      b, intr->num_components, 32, nir_ushr_imm(b, intr->src[0].ssa, 2),
      .base = const_base_dw + nir_intrinsic_base(intr) / 4);
   nir_def_replace(&intr->def, load);
   return true;
}

#define MAX_TEXTURES 4

/* texelFetch from a uniform texel buffer at binding b becomes texture slot b,
 * as a Vulkan driver's descriptor lowering would leave it. */
static bool
lower_texel(nir_builder *b, nir_instr *instr, void *data)
{
   if (instr->type != nir_instr_type_tex)
      return false;
   nir_tex_instr *tex = nir_instr_as_tex(instr);
   CHECK(tex->op == nir_texop_txf && tex->sampler_dim == GLSL_SAMPLER_DIM_BUF,
         "only texelFetch from a texel buffer is supported");
   for (int i = tex->num_srcs - 1; i >= 0; i--) {
      nir_tex_src_type type = tex->src[i].src_type;
      if (type != nir_tex_src_texture_deref && type != nir_tex_src_sampler_deref)
         continue;
      if (type == nir_tex_src_texture_deref) {
         nir_deref_instr *deref = nir_src_as_deref(tex->src[i].src);
         CHECK(deref && deref->deref_type == nir_deref_type_var,
               "texel buffer arrays are not supported");
         nir_variable *var = deref->var;
         tex->texture_index = tex->sampler_index = var->data.binding;
         BITSET_SET(b->shader->info.textures_used, var->data.binding);
      }
      nir_tex_instr_remove_src(tex, i);
   }
   return true;
}

/* The texel buffers by binding; bindings must be 0..n-1. */
static unsigned
reflect_textures(nir_shader *nir, char name[MAX_TEXTURES][32])
{
   unsigned n = 0, seen = 0;
   nir_foreach_variable_with_modes (var, nir, nir_var_uniform) {
      unsigned binding = var->data.binding;
      CHECK(glsl_type_is_sampler(var->type) && binding < MAX_TEXTURES &&
               !var->data.descriptor_set && !(seen & (1u << binding)),
            "uniform is not a texel buffer at set 0");
      seen |= 1u << binding;
      snprintf(name[binding], 32, "%s", var->name ? var->name : "");
      n++;
   }
   CHECK(seen == (1u << n) - 1, "texel buffer bindings are not 0..n-1");
   return n;
}

static uint32_t *
read_spirv(const char *path, size_t *words)
{
   FILE *f = fopen(path, "rb");
   CHECK(f, "cannot open input");
   static uint32_t buf[1 << 18];
   size_t n = fread(buf, 1, sizeof(buf), f);
   CHECK(feof(f) && n > 20 && n % 4 == 0, "bad SPIR-V size");
   fclose(f);
   CHECK(buf[0] == 0x07230203, "bad SPIR-V magic");
   *words = n / 4;
   return buf;
}

int
main(int argc, char **argv)
{
   CHECK(argc == 4, "usage: adreno-offline <in.spv> <out.code> <out.meta.json>");

   glsl_type_singleton_init_or_ref();

   /* The target is fixed: Adreno 650 (SM8250). */
   const struct fd_dev_id dev_id = {.gpu_id = GPU_ID};
   const struct fd_dev_info *info = fd_dev_info_raw(&dev_id);
   CHECK(info && info->chip == 6, "Mesa has no A650 entry");

   struct ir3_compiler_options copts = {
      .bindless_fb_read_descriptor = -1,
      .disable_cache = true,
   };
   struct ir3_compiler *compiler = ir3_compiler_create(NULL, &dev_id, info, &copts);

   const struct spirv_to_nir_options sopts = {
      .environment = NIR_SPIRV_VULKAN,
      .ubo_addr_format = nir_address_format_vec2_index_32bit_offset,
      .ssbo_addr_format = nir_address_format_vec2_index_32bit_offset,
      .phys_ssbo_addr_format = nir_address_format_64bit_global,
      .push_const_addr_format = nir_address_format_logical,
      .shared_addr_format = nir_address_format_32bit_offset,
   };

   size_t words;
   uint32_t *spv = read_spirv(argv[1], &words);
   nir_shader *nir = spirv_to_nir(spv, words, NULL, MESA_SHADER_COMPUTE, "main",
                                  &sopts, ir3_get_compiler_options(compiler));
   CHECK(nir, "spirv_to_nir failed");
   nir_validate_shader(nir, "after spirv_to_nir");

   NIR_PASS(_, nir, nir_lower_variable_initializers, nir_var_function_temp);
   NIR_PASS(_, nir, nir_lower_returns);
   NIR_PASS(_, nir, nir_inline_functions);
   nir_remove_non_entrypoints(nir);
   NIR_PASS(_, nir, nir_lower_variable_initializers, ~0);
   NIR_PASS(_, nir, nir_split_var_copies);
   NIR_PASS(_, nir, nir_lower_var_copies);
   NIR_PASS(_, nir, nir_lower_global_vars_to_local);
   NIR_PASS(_, nir, nir_lower_vars_to_ssa);
   NIR_PASS(_, nir, nir_lower_system_values);
   NIR_PASS(_, nir, nir_opt_copy_prop);
   NIR_PASS(_, nir, nir_opt_dce);
   NIR_PASS(_, nir, nir_opt_cse);

   struct field fields[16];
   unsigned push_bytes;
   unsigned nfields = reflect_push(nir, fields, 16, &push_bytes);
   CHECK(push_bytes % 4 == 0, "push block size is not a multiple of 4");
   unsigned push_dw = push_bytes / 4;

   char textures[MAX_TEXTURES][32];
   unsigned ntex = reflect_textures(nir, textures);
   /* spirv_to_nir wraps sampled images in casts; fold them to the variable. */
   NIR_PASS(_, nir, nir_opt_deref);
   NIR_PASS(_, nir, nir_shader_instructions_pass, lower_texel,
            nir_metadata_control_flow, NULL);
   NIR_PASS(_, nir, nir_remove_dead_derefs);
   NIR_PASS(_, nir, nir_remove_dead_variables, nir_var_uniform, NULL);

   NIR_PASS(_, nir, nir_lower_explicit_io, nir_var_mem_push_const,
            nir_address_format_32bit_offset);
   NIR_PASS(_, nir, nir_lower_explicit_io, nir_var_mem_ubo | nir_var_mem_ssbo,
            nir_address_format_vec2_index_32bit_offset);
   NIR_PASS(_, nir, nir_convert_address_format, nir_var_mem_global,
            nir_address_format_64bit_global,
            nir_address_format_64bit_global_32bit_offset);
   NIR_PASS(_, nir, nir_lower_explicit_io, nir_var_mem_global,
            nir_address_format_64bit_global_32bit_offset);
   NIR_PASS(_, nir, nir_lower_vars_to_explicit_types, nir_var_mem_shared,
            shared_type_info);
   NIR_PASS(_, nir, nir_lower_explicit_io, nir_var_mem_shared,
            nir_address_format_32bit_offset);
   const struct nir_lower_compute_system_values_options csv = {0};
   NIR_PASS(_, nir, nir_lower_compute_system_values, &csv);

   struct ir3_const_allocations allocs = {0};
   unsigned push_off_vec4 = 0;
   if (push_dw) {
      unsigned vec4 = align(DIV_ROUND_UP(push_dw, 4), compiler->const_upload_unit);
      ir3_const_alloc(&allocs, IR3_CONST_ALLOC_PUSH_CONSTS, vec4,
                      compiler->const_upload_unit);
      push_off_vec4 = allocs.consts[IR3_CONST_ALLOC_PUSH_CONSTS].offset_vec4;

      const nir_lower_mem_access_bit_sizes_options mem = {
         .callback = ir3_mem_access_size_align,
         .modes = nir_var_mem_push_const,
      };
      NIR_PASS(_, nir, nir_lower_mem_access_bit_sizes, &mem);
      unsigned base_dw = push_off_vec4 * 4;
      NIR_PASS(_, nir, nir_shader_intrinsics_pass, lower_push,
               nir_metadata_control_flow, &base_dw);
   }

   ir3_nir_lower_io(nir);
   nir_shader_gather_info(nir, nir_shader_get_entrypoint(nir));

   struct ir3_shader_options opts = {
      .api_wavesize = IR3_SINGLE_OR_DOUBLE,
      .real_wavesize = IR3_SINGLE_OR_DOUBLE,
      .push_consts_type = push_dw ? IR3_PUSH_CONSTS_PER_STAGE : IR3_PUSH_CONSTS_NONE,
      .push_consts_dwords = push_dw,
      .const_allocs = allocs,
   };
   ir3_finalize_nir(compiler, &opts.nir_options, nir);

   unsigned shared_bytes = nir->info.shared_size;
   struct ir3_shader *shader = ir3_shader_from_nir(compiler, nir, &opts);
   shader->cs.req_local_mem = shared_bytes;

   const struct ir3_shader_key key = {0};
   struct ir3_shader_variant *v = ir3_shader_create_variant(shader, &key, false);
   CHECK(v && v->bin, "ir3 variant compilation failed");

   const struct ir3_info *i = &v->info;
   const struct ir3_const_state *cs = ir3_const_state(v);
   CHECK(!v->constant_data_size, "NIR constant data is not supported");
   CHECK(!v->need_driver_params, "driver params are not supported");
   CHECK(!v->num_uavs && !cs->num_ubos, "descriptors are not supported");
   CHECK(v->num_samp == ntex, "compiled texture count differs from the source");
   CHECK(!v->local_size_variable, "variable local size is not supported");
   CHECK(!(v->bindless_ibo || v->bindless_ubo || v->bindless_tex || v->bindless_samp),
         "bindless is not supported");

   /* Immediates the hardware setup must load into the constant file, clipped
    * to constlen (same rule as Mesa computerator, a6xx.cc cs_const_emit). */
   unsigned imm_off = cs->allocs.max_const_offset_vec4 * 4;
   unsigned imm_dw = align(v->imm_state.count, 4);
   if (imm_off >= v->constlen * 4)
      imm_dw = 0;
   else if (imm_off + imm_dw > v->constlen * 4)
      imm_dw = v->constlen * 4 - imm_off;
   CHECK(!push_dw || push_off_vec4 * 4 + push_dw <= v->constlen * 4,
         "constlen does not cover the push block");

   FILE *bin = fopen(argv[2], "wb");
   CHECK(bin && fwrite(v->bin, 1, i->size, bin) == i->size && !fclose(bin),
         "cannot write code");

   FILE *m = fopen(argv[3], "w");
   CHECK(m, "cannot write metadata");
#define U(name, val) fprintf(m, "  \"%s\": %u,\n", name, (unsigned)(val))
   fprintf(m, "{\n");
   U("gpu_id", GPU_ID);
   U("gpu_gen", compiler->gen);
   U("code_bytes", i->size);
   U("instr_bytes", i->sizedwords * 4);
   U("instr_count", i->sizedwords / 2);
   U("instr_count_expanded", i->instrs_count);
   U("preamble_instr_count", i->preamble_instrs_count);
   U("instrlen", v->instrlen);
   U("full_regs", i->max_reg + 1);
   U("half_regs", i->max_half_reg + 1);
   U("branchstack", ir3_shader_branchstack_hw(v));
   U("constlen_vec4", v->constlen);
   U("local_size_x", v->local_size[0]);
   U("local_size_y", v->local_size[1]);
   U("local_size_z", v->local_size[2]);
   U("shared_bytes", v->shared_size);
   U("pvt_bytes_per_fiber", v->pvtmem_size);
   U("pvt_per_wave", v->pvtmem_per_wave);
   U("double_threadsize", i->double_threadsize);
   U("merged_regs", v->mergedregs);
   U("early_preamble", v->early_preamble);
   U("has_barrier", v->has_barrier);
   U("local_id_regid", ir3_find_sysval_regid(v, SYSTEM_VALUE_LOCAL_INVOCATION_ID));
   U("workgroup_id_regid", ir3_find_sysval_regid(v, SYSTEM_VALUE_WORKGROUP_ID));
   U("instr_align_bytes", compiler->instr_align * 8);
   U("max_shared_bytes", info->cs_shared_mem_size);
   U("fibers_per_sp", info->fibers_per_sp);
   U("num_sp_cores", info->num_sp_cores);
   U("push_bytes", push_bytes);
   U("push_const_dword", push_off_vec4 * 4);
   U("imm_const_dword", imm_dw ? imm_off : 0);
   if (ntex) {
      U("num_textures", ntex);
      fprintf(m, "  \"textures\": [");
      for (unsigned k = 0; k < ntex; k++)
         fprintf(m, "%s\"%s\"", k ? ", " : "", textures[k]);
      fprintf(m, "],\n");
   }
   fprintf(m, "  \"immediates\": [");
   for (unsigned k = 0; k < imm_dw; k++)
      fprintf(m, "%s%u", k ? ", " : "",
              k < v->imm_state.count ? v->imm_state.values[k] : 0);
   fprintf(m, "],\n  \"push_members\": [");
   for (unsigned k = 0; k < nfields; k++)
      fprintf(m, "%s\n    {\"name\": \"%s\", \"offset\": %u, \"size\": %u}",
              k ? "," : "", fields[k].name, fields[k].offset, fields[k].size);
   fprintf(m, "\n  ]\n}\n");
   CHECK(!fclose(m), "cannot write metadata");
   return 0;
}
