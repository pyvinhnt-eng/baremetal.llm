/*
 * Assembles hand-written ir3 text with Mesa's assembler (MIT, commit of
 * fetch-mesa.sh): no scheduling, no register allocation, no inserted nops.
 * Writes the code and the same metadata JSON as adreno-offline, for pack.py.
 *
 *   ir3-asm <in.ir3> <out.code> <out.meta.json>
 */
#include <stdio.h>
#include <stdlib.h>

#include "common/freedreno_dev_info.h"
#include "ir3/ir3_assembler.h"
#include "ir3/ir3_compiler.h"
#include "ir3/ir3_shader.h"

#define GPU_ID 650

#define CHECK(c, msg)                                                          \
   do {                                                                        \
      if (!(c)) {                                                              \
         fprintf(stderr, "ir3-asm: %s\n", msg);                                \
         exit(1);                                                              \
      }                                                                        \
   } while (0)

int
main(int argc, char **argv)
{
   CHECK(argc == 4, "usage: ir3-asm <in.ir3> <out.code> <out.meta.json>");

   const struct fd_dev_id dev_id = {.gpu_id = GPU_ID};
   const struct fd_dev_info *info = fd_dev_info_raw(&dev_id);
   CHECK(info && info->chip == 6, "Mesa has no A650 entry");
   struct ir3_compiler_options copts = {
      .bindless_fb_read_descriptor = -1,
      .disable_cache = true,
   };
   struct ir3_compiler *compiler = ir3_compiler_create(NULL, &dev_id, info, &copts);

   FILE *in = fopen(argv[1], "r");
   CHECK(in, "cannot open input");
   struct ir3_kernel_info kernel = {0};
   struct ir3_shader *shader = ir3_parse_asm(compiler, &kernel, in);
   CHECK(shader, "assembly failed");
   fclose(in);
   CHECK(!kernel.num_bufs, "@buf is not supported: addresses are push constants");

   struct ir3_shader_variant *v = shader->variants;
   const struct ir3_info *i = &v->info;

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
   U("preamble_instr_count", 0);
   U("instrlen", v->instrlen);
   U("full_regs", i->max_reg + 1);
   U("half_regs", i->max_half_reg + 1);
   U("branchstack", 0);
   U("constlen_vec4", v->constlen);
   U("local_size_x", v->local_size[0]);
   U("local_size_y", v->local_size[1]);
   U("local_size_z", v->local_size[2]);
   U("shared_bytes", 0);
   U("pvt_bytes_per_fiber", 0);
   U("pvt_per_wave", v->pvtmem_per_wave);
   U("double_threadsize", i->double_threadsize);
   U("merged_regs", v->mergedregs);
   U("early_preamble", 0);
   U("has_barrier", 0);
   U("local_id_regid", ir3_find_sysval_regid(v, SYSTEM_VALUE_LOCAL_INVOCATION_ID));
   U("workgroup_id_regid", ir3_find_sysval_regid(v, SYSTEM_VALUE_WORKGROUP_ID));
   U("instr_align_bytes", compiler->instr_align * 8);
   U("max_shared_bytes", info->cs_shared_mem_size);
   U("fibers_per_sp", info->fibers_per_sp);
   U("num_sp_cores", info->num_sp_cores);
   /* The probes' push block: three 64-bit addresses in c0.x to c1.y. */
   U("push_bytes", 24);
   U("push_const_dword", 0);
   U("imm_const_dword", 0);
   fprintf(m, "  \"immediates\": [],\n  \"push_members\": ["
              "\n    {\"name\": \"x\", \"offset\": 0, \"size\": 8},"
              "\n    {\"name\": \"m\", \"offset\": 8, \"size\": 8},"
              "\n    {\"name\": \"y\", \"offset\": 16, \"size\": 8}\n  ]\n}\n");
   CHECK(!fclose(m), "cannot write metadata");
   return 0;
}
