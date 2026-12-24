#!/usr/bin/env python3
"""The second half of the build: packages every kernel holding dp2acc with the
compiler that obeys the source parity rule (dp2acc-parity.patch), under the
names the manifest gives them, and the hand-written marker probe. Fails if a
packaged listing, other than the probe's, holds a dp2acc the hardware misreads.

  pack_side.py <tooldir> <builddir> <outdir>     (run by side/build.sh)
"""
import hashlib
import json
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import gen_probe_regs  # noqa: E402
import pack  # noqa: E402

FILES = ["ir3_asm.c", "meson.build.add", "build.sh", "dp2acc-parity.patch", "pack_side.py"]


def same_parity(listing):
    """The dp2acc lines of a listing whose three source registers are all even
    or all odd: those the A650 misreads. A source that is no register, or a
    half register, is reported too, as the rule does not cover it."""
    def number(operand):
        m = re.fullmatch(r"r(\d+)\.([xyzw])", operand)
        return 4 * int(m[1]) + "xyzw".index(m[2]) if m else None

    bad = []
    for line in listing.splitlines():
        if "dp2acc" not in line:
            continue
        operands = line.split("dp2acc", 1)[1].split(None, 1)[1].split(",")
        sources = [number(o.strip()) for o in operands[1:]]
        if len(sources) != 3 or None in sources or len({n & 1 for n in sources}) != 2:
            bad.append(line.strip())
    return bad


def revision(tool):
    """What decides the code of a side kernel."""
    h = hashlib.sha256(pack.compiler_revision(tool))
    for f in FILES:
        data = (tool / "side" / f).read_bytes()
        h.update(f.encode() + b"\0" + str(len(data)).encode() + b"\0" + data)
    return h.digest()


def kernels(tool):
    """(manifest entry, source file, is assembly) of each kernel built here."""
    for k in gen_probe_regs.manifest():
        yield k, tool / "side/ir3" / (k["name"] + ".ir3"), True
    for k in json.loads((tool / "manifests/kernels.json").read_text())["kernels"]:
        if k["name"].endswith("_dp2"):
            yield k, tool / "examples" / (k["name"] + ".comp"), False


def build(tool, bdir, out):
    rev = revision(tool)
    freedreno = bdir / "mesa-build/src/freedreno"
    work = bdir / "work"
    work.mkdir(exist_ok=True)
    sums = dict(reversed(l.split()) for l in (out / "SHA256SUMS").read_text().splitlines())
    for k, src, asm_source in kernels(tool):
        name = k["name"]
        spv, code_file, meta_file = (work / (name + e) for e in (".spv", ".code", ".json"))
        if asm_source:
            subprocess.run([freedreno / "offline/ir3-asm", src, code_file, meta_file], check=True)
        else:
            subprocess.run([bdir / "prefix/bin/glslang", "--target-env", "vulkan1.2", "-V",
                            "--quiet", "-o", spv, src], check=True)
            subprocess.run([freedreno / "offline/adreno-offline", spv, code_file, meta_file],
                           check=True)
        meta = json.loads(meta_file.read_text())
        source_hash = hashlib.sha256(src.read_bytes()).digest()
        pkg = pack.package(meta, code_file.read_bytes(), k["params"], k["numeric"],
                           source_hash, rev)
        (out / (name + ".akp")).write_bytes(pkg)
        pack.extract(out / (name + ".akp"), work / (name + ".packaged"))
        asm = subprocess.run([freedreno / "isa/ir3-disasm", "-g", "FD650",
                              work / (name + ".packaged")], check=True,
                             capture_output=True).stdout
        (out / (name + ".asm")).write_bytes(asm)
        meta["source_sha256"] = source_hash.hex()
        meta["compiler_revision"] = rev.hex()
        meta["package_bytes"] = len(pkg)
        (out / (name + ".json")).write_text(json.dumps(meta, indent=2) + "\n")
        sums[name + ".akp"] = hashlib.sha256(pkg).hexdigest()
        print("%-20s %5d instr  %d full regs" % (name, meta["instr_count"], meta["full_regs"]))
    (out / "SHA256SUMS").write_text("".join("%s  %s\n" % (v, n) for n, v in sums.items()))
    probes = [k["name"] for k in gen_probe_regs.manifest()]
    for listing in sorted(out.glob("*.asm")):
        bad = same_parity(listing.read_text())
        if bad and listing.stem not in probes:
            sys.exit("%s: dp2acc sources of one parity: %s" % (listing.name, bad))


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    build(*(pathlib.Path(a) for a in sys.argv[1:]))
