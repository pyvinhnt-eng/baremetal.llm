# adreno-compiler

Offline compiler from GLSL compute shaders to Adreno 650 native code, packaged
for `crates/adreno-package`. Host build tool only. Design, evidence and limits:
`docs/phase26/IR3-COMPILER.md`.

```sh
PYTHON=python3.12 ./build.sh          # regenerate artifacts/ (Python >= 3.10)
PYTHON=python3.12 side/build.sh       # then: the dp2acc kernels and the marker probe
python3 -B tests/check_artifacts.py   # checks the committed files; no Mesa
python3 -B tests/host_exec.py         # runs the generated GLSL as C++; no Mesa
python3 -B tests/check_probe_regs.py  # interprets the hand-written probes; no Mesa
python3 -B gen_kernels.py             # rewrites the generated shaders
PYTHON=python3.12 tests/reproducible.sh   # two clean builds, byte comparison
```

Needs Apple clang or another C/C++17 compiler, `cmake`, `flex`, `pkg-config`,
`curl`, `patch`. Meson, ninja, Mako, PyYAML, bison, glslang and Mesa are fetched
with pinned SHA-256 into `target/adreno/`. Nothing is installed system-wide.

| Path | Contents |
|---|---|
| `examples/` | the GLSL kernels |
| `manifests/kernels.json` | parameter names, types, access, numeric modes |
| `compiler/` | the harness, built inside the Mesa tree |
| `patches/` | two small Mesa meson patches |
| `side/` | the second half of the build: the `dp2acc` source parity fix (`dp2acc-parity.patch`), which rebuilds every kernel holding `dp2acc`, and the hand-written marker probe; own revision |
| `artifacts/` | packages (`.akp`), disassembly (`.asm`), metadata (`.json`), `SHA256SUMS` |

After any change to a file the compiler revision covers (`build.sh`,
`fetch-mesa.sh`, `pack.py`, `requirements.txt`, `patches/`, `compiler/`), run
`build.sh`, then `side/build.sh`, and commit the new artifacts. `build.sh`
writes the `dp2acc` packages without the fix and `SHA256SUMS` without the probe;
**always run `side/build.sh` after it**. `tests/check_artifacts.py` fails otherwise.

`loads.py` prints each matrix kernel's loads, sync waits and issue slots from the
listings; `gen_kernels.py` `VARIANTS` are the other load patterns
(`docs/phase26/GPU-KERNEL-OPTIMIZATION.md`).
