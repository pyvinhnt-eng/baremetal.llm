# Phase 26C: offline Adreno 650 compiler and kernel package

**A compiled shader is not hardware execution.** Nothing here has run on a GPU,
a phone or an emulator. No result of any kernel is known.

## Status

| Item | Level |
|---|---|
| ir3, libvtn (SPIR-V to NIR) and `ir3-disasm` build on macOS arm64 (Apple clang 21) | HOST TESTED |
| 23 kernels compile to A650 code with Mesa ir3 (quantized: [`GPU-KERNELS.md`](GPU-KERNELS.md); those with `dp2acc` through a patched pass: [`DP2ACC-STUDY.md`](DP2ACC-STUDY.md)); 1 more is hand-written ir3 assembled by it | HOST TESTED |
| Two clean builds give byte-identical output, equal to the committed files | HOST TESTED |
| Disassembly of the packaged bytes has the intended operations | HOST TESTED (text check) |
| Package parser: rejection and mutation tests, clippy | HOST TESTED |
| Parser builds for `aarch64-unknown-none` | CROSS-COMPILED |
| Kernel execution, numerical results, register programming | NOT TESTED |
| OpenCL C frontend (optional in the brief) | NOT TESTED, not investigated |
| Builds on Linux | NOT TESTED |

## Pipeline

GLSL -> glslang 16.7.0 -> SPIR-V -> Mesa `spirv_to_nir` -> lowering in
`tools/adreno-compiler/compiler/adreno_offline.c` -> `ir3_shader_from_nir` ->
`ir3_shader_create_variant` -> `pack.py`. The target is set explicitly:
`fd_dev_id{.gpu_id = 650}`, Mesa's `a6xx_gen3` entry.

One macOS-independent problem blocked the first build: with no GL or Vulkan
driver selected, Mesa builds NIR headers only, so ir3 cannot link.
`patches/0001` turns full NIR on for the freedreno tools; `patches/0002` adds
the harness directory. Mesa is otherwise unmodified.

## Sources

| Source | Pin | License |
|---|---|---|
| Mesa 26.3.3 release tarball, tag commit `fdf425f62482414d8de33b623f2519819b5cb6a0` | SHA-256 `36d5dd6f…df025` | MIT |
| glslang 16.7.0, commit `d1af4663be4afac702c852479b233a93272165b9` | SHA-256 `68b6beb0…c04e` | BSD-3-Clause and others |
| GNU bison 3.8.2 (build tool only, not linked) | SHA-256 `9bba0214…5bf2` | GPL-3.0 |
| Python wheels | `requirements.txt` hashes | per package |

The Mesa tarball hash is of the file as downloaded; no upstream checksum file
was found at the release URL. The harness and the parser are new Apache-2.0
code. No GPL code is copied into the workspace.

OpenUnifiedNPU (private, commit `61597cda397001a2be2ff0fd0f3bc57db6c6894b`) was
only looked at; no file was copied. Its Vulkan shaders bind SSBO descriptors and
some canonicalise NaN (`backends/vulkan/shaders/add_f32.comp`); the kernels here
do neither.

## Kernel ABI

- The only resource is one `push_constant` block. Buffers are 64-bit GPU
  addresses in it (`buffer_reference`), read with `ldg` and written with `stg`.
  There are no UAV, UBO or texture descriptors and no driver params.
- A driver loads the push block into the constant file at `push_const_dword`,
  and the package's immediates, if any, at `imm_const_dword`.
- `gl_LocalInvocationID` arrives in `local_id_regid` and `gl_WorkGroupID` in
  `workgroup_id_regid` (`0xfc` means unused).
- Buffers need 4-byte alignment. Index arithmetic in the shaders is 32-bit:
  keep element counts, including `rows*cols` and `m*k`, below 2^30.
- A count of zero means zero workgroups: do not dispatch.

| Kernel | Operation | Local size | Groups to dispatch | Instr. | Full regs | constlen (vec4) | Shared bytes |
|---|---|---|---|---|---|---|---|
| noop | nothing | 1 | any | 16 | 0 | 0 | 0 |
| add_i32 | `c = a + b` (wraps) | 64 | ceil(n/64) | 32 | 3 | 4 | 0 |
| add_f32 | `c = a + b` | 64 | ceil(n/64) | 32 | 3 | 4 | 0 |
| mul_f32 | `c = a * b` | 64 | ceil(n/64) | 32 | 3 | 4 | 0 |
| dot_f32 | one partial sum per group | 64 | ceil(n/64) | 112 | 8 | 4 | 256 |
| gemv_f32 | `y = A x`, row-major | 64 | ceil(rows/64) | 48 | 4 | 4 | 0 |
| gemm_f32 | `C = A B`, row-major | 8x8 | (ceil(n/8), ceil(m/8)) | 52 | 5 | 4 | 0 |

"Instr." includes Mesa's NOP padding. Lengths that are not a multiple of the
group size are handled by a bounds test in each invocation. The exact values
are in `artifacts/*.json`.

## Numerical contract

- Float operations are IEEE binary32 adds and multiplies, each rounded. The
  GLSL is `precise`, and the SPIR-V carries `NoContraction`. GEMV and GEMM use
  `mad.f32`, which Mesa states is unfused on a6xx
  (`src/freedreno/ir3/ir3_compiler_nir.c:736`), so it rounds twice like `mul`
  then `add`. SOURCE VERIFIED only.
- `dot_f32` sums a group as a pairwise tree (stride 1, 2, ... 32). The caller
  adds the partials in index order, so the result differs from a sequential sum.
- Rounding mode, denormals, NaN payloads and signed zero on the A650 are
  NOT TESTED. Parity with the CPU backends needs a hardware run.

## Package format

Version 1, little-endian; the layout is in the crate documentation
(`crates/adreno-package/src/lib.rs`). It carries every field of brief section 7.
"Compiler revision" is a SHA-256 over the build scripts, pinned hashes, patches
and harness. "Source hash" is the SHA-256 of the `.comp` file.

The parser is `no_std`, no alloc, `forbid(unsafe_code)`. It rejects other GPUs,
unknown versions and feature bits, truncation, trailing bytes, CRC mismatch,
non-contiguous or overflowing offsets, wrong code length or entry, texture
(category 5) instructions, a program without `end`, resources over the limits in
the crate, and bad constant or parameter layouts.

Packages are trusted build artifacts, to be embedded with `include_bytes!`.
CRC-32 catches corruption, not tampering. The parser does not decode
instructions beyond the two checks above, so it cannot show that code is safe.
Nothing may load a package from a model file or other runtime input.

## Checks

```sh
tools/adreno-compiler/tests/reproducible.sh        # PYTHON=python3.15 on the build host
python3 -B tools/adreno-compiler/tests/check_artifacts.py
python3 -B tools/adreno-compiler/tests/host_exec.py # GLSL source run as C++
cargo test -p adreno-package
cargo clippy -p adreno-package --all-targets -- -D warnings
cargo build -p adreno-package --target aarch64-unknown-none
```

`check_artifacts.py` checks hashes, CRC, that each listing is of the packaged
words, the operation counts, and that every parameter's constant register is
read. The disassembler is Mesa's `ir3-disasm`, run as a separate program on the
bytes taken out of the package. It shares Mesa's instruction tables with the
assembler, so it is not a second implementation of the encoding.

## For the driver (open)

Mesa's `computerator` (`src/freedreno/computerator/a6xx.cc`, MIT) shows the
register and packet sequence: `cs_program_emit_regs` for `SP_CS_*` state and
`cs_const_emit` for `CP_LOAD_STATE6` constants. Still to do there:

- shared-memory size field, const RAM mode and `HLSQ` writes on A650;
- private memory (no kernel here uses it; the parser allows up to 8 KiB per
  fiber, so a driver must reject what it does not allocate);
- cache flushes around `stg`/`ldg` and the completion fence;
- the chip ID the phone reports: the harness selects by GPU ID 650 only.
