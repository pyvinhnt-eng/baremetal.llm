#!/usr/bin/env python3
"""Runs the generated shaders' GLSL source on the host, as C++, over their
test vectors and compares every output bit.

This checks the shader *source* (layouts, indexing, sign handling, order)
against the scalar backend. It is not ir3 code, not the Adreno and not its
float behaviour: it says nothing about what the phone will compute.

Needs a C++20 compiler (CXX, default c++). Built with ASan and UBSan, so a
read or write past a buffer fails."""
import concurrent.futures
import json
import os
import pathlib
import re
import struct
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent.parent
VECTORS = HERE.parent / "kgsl-run/vectors"
sys.path.insert(0, str(HERE))
import gen_kernels  # noqa: E402

SHIM = r"""
#include <algorithm>
#include <barrier>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <thread>
#include <vector>
typedef uint32_t uint;
using std::min;
struct uvec4 {
    uint x, y, z, w;
    uvec4() = default;
    uvec4(uint a) : x(a), y(a), z(a), w(a) {}
    uvec4(uint a, uint b, uint c, uint d) : x(a), y(b), z(c), w(d) {}
};
static uvec4 operator&(uvec4 a, uvec4 b) { return {a.x & b.x, a.y & b.y, a.z & b.z, a.w & b.w}; }
static uvec4 operator^(uvec4 a, uvec4 b) { return {a.x ^ b.x, a.y ^ b.y, a.z ^ b.z, a.w ^ b.w}; }
static uvec4& operator^=(uvec4& a, uvec4 b) { return a = a ^ b; }
struct vec4 {
    float x, y, z, w;
    vec4() = default;
    vec4(float a, float b, float c, float d) : x(a), y(b), z(c), w(d) {}
};
static uvec4 operator>>(uvec4 a, uint n) { return {a.x >> n, a.y >> n, a.z >> n, a.w >> n}; }
static uint bitfieldExtract(uint v, int at, int bits) { return (v >> at) & ((1u << bits) - 1u); }
static int bitfieldExtract(int v, int at, int bits) {
    return int32_t(uint32_t(v) << (32 - at - bits)) >> (32 - bits);
}
static int dotPacked4x8EXT(int a, uint b) {
    int s = 0;
    for (int i = 0; i < 4; i++) s += int8_t(uint32_t(a) >> (8 * i)) * int((b >> (8 * i)) & 0xffu);
    return s;
}
struct usamplerBuffer { const uvec4* v; };
static uvec4 texelFetch(usamplerBuffer t, int i) { return t.v[i]; }
static float uintBitsToFloat(uint v) { float f; memcpy(&f, &v, 4); return f; }
static uint floatBitsToUint(float f) { uint v; memcpy(&v, &f, 4); return v; }
struct uvec3 { uint x, y, z; };
static thread_local uvec3 gl_GlobalInvocationID, gl_LocalInvocationID, gl_WorkGroupID;
// One workgroup at a time runs on LOCAL threads where there is shared memory.
static std::barrier<> group(LOCAL);
static void barrier() { group.arrive_and_wait(); }
static uint word() {
    uint v;
    if (fread(&v, 4, 1, stdin) != 1) __builtin_trap();
    return v;
}
"""


def translate(source, params):
    s = re.sub(r"^#(version|extension).*$", "", source, flags=re.M)
    local = int(re.search(r"layout\(local_size_x = (\d+)\) in;", s).group(1))
    s = re.sub(r"layout\(local_size_x = \d+\) in;", "", s)
    s = re.sub(r"layout\(buffer_reference[^)]*\) \w+ buffer (\w+) \{ (\w+) v\[\]; \};",
               r"struct \1 { \2* v; };", s)
    s = re.sub(r"layout\(push_constant\) uniform Push \{(.*?)\} p;", r"static struct Push {\1} p;", s)
    s = re.sub(r"layout\(set = 0, binding = 0\) uniform usamplerBuffer (\w+);",
               r"static usamplerBuffer \1;", s)
    s = s.replace("[[dont_unroll]]", "")
    s = s.replace("precise ", "").replace("void main()", "static void kernel()")
    shared = "\nshared " in s
    s = re.sub(r"^shared (\w+) (\w+)\[(\d+)u\];", r"static \1 \2[\3];", s, flags=re.M)
    if "layout(" in s:
        sys.exit("untranslated layout")
    main = ["int main() {", "    uint gx = word(), gy = word();",
            "    std::vector<std::vector<uint>> b(word());",
            "    for (auto& v : b) { v.resize(word()); for (auto& w : v) w = word(); }"]
    scalar_names = [p[0] for p in params if p[1] == "u32"]
    pointer_names = [p[0] for p in params if p[1] != "u32"]
    main += ["    p.%s = word();" % n for n in scalar_names]
    textures = [p[0] for p in params if p[1] == "tex_u32"]
    for i, n in enumerate(pointer_names):
        target = n + ".v" if n in textures else "p." + n + ".v"
        main.append("    %s = reinterpret_cast<decltype(%s)>(b[%d].data());" % (target, target, i))
    if shared:
        main += ["    for (uint y = 0; y < gy; y++)",
                 "        for (uint w = 0; w < gx; w++) {",
                 "            std::vector<std::thread> fibers;",
                 "            for (uint l = 0; l < LOCAL; l++)",
                 "                fibers.emplace_back([w, l, y] {",
                 "                    gl_GlobalInvocationID = {w * LOCAL + l, y, 0};",
                 "                    gl_LocalInvocationID = {l, 0, 0};",
                 "                    gl_WorkGroupID = {w, y, 0};",
                 "                    kernel();",
                 "                });",
                 "            for (auto& f : fibers) f.join();",
                 "        }"]
    else:
        main += ["    for (uint y = 0; y < gy; y++)",
                 "        for (uint x = 0; x < gx * LOCAL; x++) {",
                 "            gl_GlobalInvocationID = {x, y, 0};",
                 "            gl_LocalInvocationID = {x % LOCAL, 0, 0};",
                 "            gl_WorkGroupID = {x / LOCAL, y, 0};",
                 "            kernel();",
                 "        }"]
    main += [
             "    for (auto& v : b) fwrite(v.data(), 4, v.size(), stdout);",
             "    return 0;", "}"]
    return "#define LOCAL %du\n" % local + SHIM + s + "\n".join(main) + "\n"


def read_vectors(path):
    data = path.read_bytes()
    words = list(struct.unpack("<%dI" % (len(data) // 4), data))
    at = 0

    def take(n=1):
        nonlocal at
        out = words[at:at + n]
        at += n
        assert len(out) == n, "truncated"
        return out

    assert take(2) == [0x56544D42, 1]
    cases = []
    for _ in range(take()[0]):
        flags, scalars, buffers = take(3)
        groups = take(3)
        take(4)
        case = {"bench": flags == 1, "groups": groups, "scalars": take(scalars), "buffers": []}
        for _ in range(buffers):
            role, length, stored = take(3)
            expand = lambda w: (w * (length // len(w) + 1))[:length]
            given = expand(take(stored)) if role & 1 else None
            want = expand(take(stored)) if role & 2 else None
            case["buffers"].append((length, given, want))
        cases.append(case)
    assert at == len(words)
    return cases


def vector_names(kernel):
    """gemv_q4_0_dp2 -> gemv_q4_0; only the TQ1 batch kernels have their own.
    The dot kernels have a second file for wrap-around."""
    if kernel.startswith("gemm_tq1"):
        return [kernel]
    stem = re.sub(r"_(i32|dp2)$", "", kernel)
    # The access-pattern kernels compute the words of the kernel they vary.
    stem = re.sub(r"^(gemv_t2r4)p\d+(_tex)$", r"\1s\2", stem)
    stem = re.sub(r"^(gemv_t2r4g)p(_tex)$", r"\1\2", stem)
    # Probes that compute the same words share a file.
    return [stem, stem + "_wrap"] if stem.startswith("dot_") else [stem]


def run(binary, case, buffers):
    words = [case["groups"][0], case["groups"][1], len(buffers)]
    for length, given, _ in buffers:
        words += [length] + (given if given is not None else [0xa5a5a5a5] * length)
    words += case["scalars"]
    out = subprocess.run([binary], input=struct.pack("<%dI" % len(words), *words),
                         capture_output=True)
    if out.returncode:
        return "crashed: " + out.stderr.decode(errors="replace")[:2000]
    got = list(struct.unpack("<%dI" % (len(out.stdout) // 4), out.stdout))
    at = 0
    for i, (length, given, want) in enumerate(buffers):
        now = got[at:at + length]
        at += length
        expect = want if want is not None else given
        bad = [k for k in range(length) if now[k] != expect[k]]
        if bad:
            return "buffer %d: %d words differ, first at %d: got %08x, want %08x" % (
                i, len(bad), bad[0], now[bad[0]], expect[bad[0]])
    return None


def check(tmp, kernel, source, params, dumped=None):
    cpp = tmp / (kernel + ".cpp")
    cpp.write_text(translate(source, params))
    binary = tmp / kernel
    subprocess.run([os.environ.get("CXX", "c++"), "-std=c++20", "-pthread", "-O1", "-fwrapv",
                    "-ffp-contract=off", "-fsanitize=address,undefined",
                    "-fno-sanitize-recover=all", "-o", binary, cpp], check=True)
    files = [dumped] if dumped else [VECTORS / (n + ".bmtv") for n in vector_names(kernel)]
    cases = [c for f in files for c in read_vectors(f)]
    short = [c for c in cases if not c["bench"]]
    # The smallest bench case too: it checks the periodic form.
    chosen = short + [c for c in cases if c["bench"]][:1]
    for n, case in enumerate(chosen):
        error = run(binary, case, case["buffers"])
        if error:
            return "%s case %d: %s" % (kernel, n, error)
    # The check must be able to fail: one flipped expected bit is reported.
    case = chosen[0]
    bad = [(n, g, None if w is None else [w[0] ^ 1] + w[1:]) for n, g, w in case["buffers"]]
    if run(binary, case, bad) is None:
        return kernel + ": a wrong expected word was not reported"
    return None


def main():
    """With a directory argument: only the kernels that have a <name>.bmtv there
    (`VARIANTS_DUMP` of kgsl-run's tests)."""
    made = list(gen_kernels.kernels())
    where = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None
    if where:
        made = [k for k in made if (where / (k[0] + ".bmtv")).exists()]
        if not made:
            sys.exit("no <kernel>.bmtv in " + str(where))
    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            done = [pool.submit(check, tmp, name, (HERE / "examples" / (name + ".comp")).read_text(),
                                params, where and where / (name + ".bmtv"))
                    for name, _, _, params in made]
            errors = [d.result() for d in done if d.result()]
    print("\n".join(errors) or "host execution of the GLSL source OK: %d kernels" % len(made))
    return bool(errors)


if __name__ == "__main__":
    sys.exit(main())
