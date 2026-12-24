#!/usr/bin/env python3
"""Checks the committed artifacts: hashes, checksums, and that the disassembly
of the packaged bytes does the intended operation. Standard library only; needs
no Mesa. This reads text: it is not execution, on any device or emulator."""
import hashlib
import json
import pathlib
import re
import sys
import zlib

HERE = pathlib.Path(__file__).resolve().parent.parent
ART = HERE / "artifacts"
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE / "side"))
import gen_kernels  # noqa: E402
import gen_probe_regs  # noqa: E402
import pack  # noqa: E402
import pack_side  # noqa: E402

# name: {mnemonic: exact number of occurrences}
EXPECT = {
    "noop": {"ldg": 0, "stg": 0},
    "add_i32": {"ldg.a.u32": 2, "add.f": 0, "mul.f": 0, "stg.a.u32": 1},
    "add_f32": {"ldg.a.u32": 2, "add.f": 1, "mul.f": 0, "mad.f32": 0, "stg.a.u32": 1},
    "mul_f32": {"ldg.a.u32": 2, "add.f": 0, "mul.f": 1, "mad.f32": 0, "stg.a.u32": 1},
    # one product, six pairwise-tree levels of one add and one barrier each
    "dot_f32": {"ldg.a.u32": 2, "mul.f": 1, "add.f": 6, "bar.g": 6, "stg.a.u32": 1},
    "gemv_f32": {"ldg.a.u32": 2, "mad.f32": 1, "jump": 1, "stg.a.u32": 1},
    "gemm_f32": {"ldg.a.u32": 2, "mad.f32": 1, "jump": 1, "stg.a.u32": 1},
}


def quantized():
    """The kernels of gen_kernels.py: a plain one must have no dot instruction,
    a DP2ACC one two per four byte products."""
    for name in ("ss", "us"):
        EXPECT["dot_%s_i32" % name] = {"dp2acc": 0, "dp4acc": 0, "stg.a.u32": 1}
        EXPECT["dot_%s_dp2" % name] = {"dp2acc": 2, "dp4acc": 0, "stg.a.u32": 1}
    for fmt, quads in (("q4_0", 8), ("q8_0", 8), ("tq1_0", 64)):
        for batch in (False, True):
            for tag, dp2 in (("i32", False), ("dp2", True)):
                tokens = gen_kernels.tokens_per(fmt, dp2) if batch else 1
                EXPECT["%s_%s_%s" % ("gemm" if batch else "gemv", fmt, tag)] = {
                    "dp2acc": 2 * quads * tokens if dp2 else 0, "dp4acc": 0,
                    # One float accumulate and one store per token.
                    "mad.f32": tokens, "stg.a.u32": tokens, "jump": 1}
    for name, (fmt, rows, per, batch, option) in gen_kernels.VARIANTS.items():
        # A DP2ACC pair per dot: 8 dots a Q4_0 or Q8_0 block, 64 a ternary
        # one, for every row and token. Load-only kernels have none.
        results = rows * (per if batch else 1)
        load = "load" in option
        dots = 0 if load else (64 if fmt == "t2" else 8) * results
        EXPECT[name] = {"dp2acc": 2 * dots, "dp4acc": 0,
                        # A "group" kernel stores each term (mul.f) and the
                        # row's fiber adds them: no multiply-add.
                        "mad.f32": 0 if load or "group" in option else results}
        # Weights of a "tex" kernel are fetched, and only those. Its four
        # 2-bit chunks are a kept loop, so each instruction is listed once for
        # all four; the load-only kernel is not a loop.
        looped = ("tex" in option or "loop" in option) and fmt == "t2" and not load
        if looped:
            EXPECT[name]["dp2acc"] //= 4
        chunks = {"q4_0": 1, "t2": 1 if looped else 4}
        EXPECT[name]["isam"] = chunks[fmt] * rows if "tex" in option else 0


def streams():
    """Pure reads: no dot product; a texel fetch per load in the loop."""
    for name, tex in gen_kernels.STREAMS.items():
        EXPECT[name] = {"dp2acc": 0, "dp4acc": 0, "stg.a.u32": 1,
                        "isam": gen_kernels.STREAM_LOADS if tex else 0}


def instructions(text):
    """(mnemonic, operands) per instruction line, sync flags removed."""
    for line in text.splitlines():
        m = re.match(r"\s*\d+\[[0-9a-f_]+\]\s+(.*)", line)
        if m:
            body = re.sub(r"^(\((sy|ss|jp|sat|eq|rpt\d|nop\d)\))+", "", m.group(1)).strip()
            if re.fullmatch(r"l\d+:", body):
                continue  # branch label, printed with the next word
            yield body.split(" ", 1)[0], body


def side():
    """What side/build.sh builds: the dp2acc kernels and the marker probe.
    Returns {name: (source file, is assembly)}."""
    out = {}
    for k, src, asm_source in pack_side.kernels(HERE):
        out[k["name"]] = (src, asm_source)
        if asm_source:
            EXPECT[k["name"]] = {"stg.a.u32": len(list(gen_probe_regs.cases())), "dp4acc": 0}
    return out


# Lines of packaged listings that ran wrong on the phone (GPU session 2,
# probe_chain8_dp2 at dea2a42: pair 5), and one of a form that ran right.
MISREAD = """ 40[66870816_0016e018] (nop3) dp2acc.mixed.low r5.z, r6.x, r3.z, r5.z
 41[66870818_4016e018] (nop3) dp2acc.mixed.high r6.x, r6.x, r3.z, r5.z
"""
READ = " 18[7682880d_000de00c] (sy)(nop3) dp2acc.mixed.low r3.y, r3.x, r1.y, r3.y\n"


def main():
    errors = []
    try:
        sys.argv[1:] = ["--check"]
        gen_kernels.main()
        gen_probe_regs.main()
    except SystemExit as e:
        errors.append(str(e))
    quantized()
    streams()
    sides = side()
    if len(pack_side.same_parity(MISREAD)) != 2 or pack_side.same_parity(READ):
        errors.append("the parity check does not tell the known listings apart")
    sums = dict(reversed(l.split()) for l in (ART / "SHA256SUMS").read_text().splitlines())
    for name, expect in EXPECT.items():
        pkg = (ART / (name + ".akp")).read_bytes()
        meta = json.loads((ART / (name + ".json")).read_text())
        if hashlib.sha256(pkg).hexdigest() != sums[name + ".akp"]:
            errors.append(name + ": SHA256SUMS")
        zeroed = pkg[:12] + b"\0\0\0\0" + pkg[16:]
        if zlib.crc32(zeroed) != int.from_bytes(pkg[12:16], "little"):
            errors.append(name + ": CRC")
        source, asm_source = sides.get(name, (HERE / "examples" / (name + ".comp"), False))
        rev = pack_side.revision(HERE) if name in sides else pack.compiler_revision(HERE)
        src = source.read_bytes()
        if hashlib.sha256(src).digest() != pkg[104:136]:
            errors.append(name + ": source hash is stale")
        if rev != pkg[136:168]:
            errors.append(name + ": compiler revision is stale; run build.sh")

        asm = (ART / (name + ".asm")).read_text()
        # The listing must be of these bytes: compare every encoded word.
        by_index = {int(n): (hi, lo) for n, hi, lo in
                    re.findall(r"(\d+)\[([0-9a-f]{8})_([0-9a-f]{8})\]", asm)}
        words = [by_index[n] for n in range(len(by_index))]
        code_off, code_len = (int.from_bytes(pkg[o:o + 4], "little") for o in (32, 36))
        listed = b"".join(bytes.fromhex(lo)[::-1] + bytes.fromhex(hi)[::-1] for hi, lo in words)
        if pkg[code_off:code_off + code_len][:len(listed)] != listed or \
                any(pkg[code_off + len(listed):code_off + code_len]):
            errors.append(name + ": disassembly does not match the packaged code")

        ops = list(instructions(asm))
        for mnemonic, count in expect.items():
            got = sum(1 for op, _ in ops if op == mnemonic or op.startswith(mnemonic + "."))
            if got != count:
                errors.append("%s: %d x %s, expected %d" % (name, got, mnemonic, count))
        # The probe holds them on purpose; no other listing may.
        if not asm_source and pack_side.same_parity(asm):
            errors.append("%s: dp2acc sources of one parity: %s"
                          % (name, pack_side.same_parity(asm)))
        if "end" not in [op for op, _ in ops]:
            errors.append(name + ": no end")
        # Every parameter in the metadata is read from its constant register.
        read = " ".join(body for _, body in ops)
        for member in meta["push_members"]:
            for k in range(member["size"] // 4):
                dword = meta["push_const_dword"] + member["offset"] // 4 + k
                reg = "c%d.%s" % (dword // 4, "xyzw"[dword % 4])
                if not re.search(r"\b" + re.escape(reg) + r"\b", read):
                    errors.append("%s: %s (%s) is never read" % (name, member["name"], reg))
    print("\n".join(errors) or "artifacts OK: %d kernels" % len(EXPECT))
    return bool(errors)


if __name__ == "__main__":
    sys.exit(main())
