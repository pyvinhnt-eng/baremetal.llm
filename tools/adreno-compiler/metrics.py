#!/usr/bin/env python3
"""Per-weight numbers of the matrix kernels, read from the committed listings,
and the ceilings in docs/phase26/GPU-KERNELS.md. ESTIMATES: nothing is run.

An "issue slot" is one instruction, plus one per (rptN), plus M per (nopM).
Stalls, cache misses and wave scheduling are not counted, so the figures can
only be better than the hardware."""
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import gen_kernels  # noqa: E402

# Assumptions, not facts about the A650: see the document.
LANES = 384  # scalar operations issued per cycle: 3 SP cores x 128 fibers
CLOCK_HZ = 670e6  # highest OPP in sm8250.dtsi; speed-bin dependent

QK = {"q4_0": 32, "q8_0": 32, "tq1_0": 256}
WEIGHT_WORDS = {"q4_0": 4 + 1, "q8_0": 8 + 1, "tq1_0": 13 + 1}  # data + scale


def loop_body(asm):
    """Instruction texts from the loop label to the jump back."""
    lines, inside = [], False
    for line in asm.splitlines():
        m = re.match(r"\s*\d+\[[0-9a-f_]+\]\s+(.*)", line)
        if not m:
            continue
        text = m.group(1)
        if re.fullmatch(r"l\d+:", text.strip()):
            inside = True
            continue
        if inside:
            lines.append(text)
            if re.sub(r"^(\([a-z]+\d?\))+", "", text).startswith("jump"):
                return lines
    raise SystemExit("no loop")


def slots(text):
    extra = sum(int(n) for n in re.findall(r"\((?:rpt|nop)(\d)\)", text))
    return 1 + extra


def numbers(name):
    fmt = re.match(r"gem[vm]_(q4_0|q8_0|tq1_0)_", name).group(1)
    tokens = 1
    if name.startswith("gemm"):
        tokens = gen_kernels.tokens_per(fmt, name.endswith("dp2"))
    body = loop_body((HERE / "artifacts" / (name + ".asm")).read_text())
    loaded = sum(int(m.group(1)) for t in body
                 for m in [re.search(r"\bldg\S* [^,]+, g\[[^\]]*\], (\d+)", t)] if m)
    meta = json.loads((HERE / "artifacts" / (name + ".json")).read_text())
    products = QK[fmt] * tokens  # weight x token pairs per loop iteration
    per_product = sum(map(slots, body)) / products
    return {
        "fmt": fmt,
        "tokens": tokens,
        "instr": meta["instr_count"],
        "slots": per_product,
        "loaded": loaded / products,
        "weight_words": WEIGHT_WORDS[fmt] / QK[fmt],
        "regs": meta["full_regs"],
        "wave": 128 if meta["double_threadsize"] else 64,
        "alu_ceiling": LANES * CLOCK_HZ / per_product,
        # Products per second that 1 GB/s of weight traffic allows, when each
        # weight is read once per `tokens` tokens.
        "per_gb": 1e9 * tokens / (WEIGHT_WORDS[fmt] * 4 / QK[fmt]),
    }


def main():
    print("| Kernel | Tokens/invocation | Instr. | Issue slots per weight-token |"
          " Words loaded per weight-token | Weight words per weight | Full regs |"
          " Wave | Issue ceiling, G weight-tokens/s |")
    print("|---|---|---|---|---|---|---|---|---|")
    for name, _, _, _ in gen_kernels.kernels():
        if re.match(r"gem[vm]_(q4_0|q8_0|tq1_0)_(i32|dp2)$", name):
            n = numbers(name)
            print("| %s | %d | %d | %.2f | %.3f | %.3f | %d | %d | %.0f |" % (
                name, n["tokens"], n["instr"], n["slots"], n["loaded"], n["weight_words"],
                n["regs"], n["wave"], n["alu_ceiling"] / 1e9))


if __name__ == "__main__":
    main()
