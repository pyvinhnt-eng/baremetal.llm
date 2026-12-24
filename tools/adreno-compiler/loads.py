#!/usr/bin/env python3
"""Loads, sync waits and issue slots of each matrix kernel's innermost block
loop, read from the committed listings. ESTIMATES of cost: nothing is run.
`loads.py [kernel...]`; without arguments every DP2ACC matrix kernel and load
kernel. docs/phase26/GPU-KERNEL-OPTIMIZATION.md."""
import collections
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import gen_kernels  # noqa: E402
from metrics import slots  # noqa: E402


def instructions(asm):
    """(label or None, instruction text) in order."""
    label = None
    for line in asm.splitlines():
        m = re.match(r"\s*\d+\[[0-9a-f_]+\]\s+(.*)", line)
        if not m:
            continue
        text = m.group(1).strip()
        if re.fullmatch(r"l\d+:", text):
            label = text[:-1]
            continue
        yield label, text
        label = None


def inner_loop(asm, chunks=1):
    """The longest loop that holds no other loop. With `chunks` > 1 that loop
    runs so often inside the block loop around it, and the result is one pass
    of the block loop."""
    code = list(instructions(asm))
    at = {label: i for i, (label, _) in enumerate(code) if label}
    loops = []
    for i, (_, text) in enumerate(code):
        m = re.search(r"\b(?:jump|br[a-z]*)\b.*#(l\d+)", text)
        if m and at.get(m.group(1), i + 1) <= i:
            loops.append((at[m.group(1)], i))
    inner = [(a, b) for a, b in loops
             if not any(a <= c and d <= b and (c, d) != (a, b) for c, d in loops)]
    if not inner:
        raise SystemExit("no loop")
    a, b = max(inner, key=lambda r: r[1] - r[0])
    body = [t for _, t in code[a:b + 1]]
    if chunks == 1:
        return body
    c, d = min(((c, d) for c, d in loops if c <= a and b <= d and (c, d) != (a, b)),
               key=lambda r: r[1] - r[0])
    return [t for _, t in code[c:d + 1]] + body * (chunks - 1)


def weights_per_iteration(name):
    """Weight x token pairs one iteration of the block loop computes."""
    if name in gen_kernels.VARIANTS:
        fmt, rows, per, batch, _ = gen_kernels.VARIANTS[name]
        tokens = per if batch else 1
    else:
        fmt = re.match(r"gem[vm]_(q4_0|q8_0|tq1_0)_", name).group(1)
        rows = 1
        tokens = gen_kernels.tokens_per(fmt, True) if name.startswith("gemm") else 1
    return {"q4_0": 32, "q8_0": 32, "tq1_0": 256, "t2": 256}[fmt] * rows * tokens


def numbers(name):
    # Fetched 2-bit weights: the four chunks of a block are a loop of its own.
    _, _, _, _, option = gen_kernels.VARIANTS.get(name, ("", 0, 0, False, ""))
    looped = name.startswith(("gemv_t2", "gemm_t2")) and "tex" in option and "load" not in option
    body = inner_loop((HERE / "artifacts" / (name + ".asm")).read_text(), 4 if looped else 1)
    loads = collections.Counter()
    words = 0
    for t in body:
        fetch = re.search(r"\bisam\S* \(u32\)\(xyzw\)", t)
        if fetch:
            loads[("isam", 4)] += 1
            words += 4
        m = re.search(r"\b(ldg|ldl)\S* [^,]+, [gl]\[[^\]]*\], (\d+)", t)
        if m:
            loads[(m.group(1), int(m.group(2)))] += 1
            words += int(m.group(2))
    products = weights_per_iteration(name)
    issue = sum(map(slots, body))
    return {
        "loads": " ".join("%d x %s.%d" % (n, op, w) for (op, w), n in sorted(loads.items())),
        "words": words / products,
        "sy": sum("(sy)" in t for t in body),
        "ss": sum("(ss)" in t for t in body),
        "slots": issue / products,
        "ceiling": 384 * 670e6 / (issue / products) / 1e9,
    }


def main():
    names = sys.argv[1:] or [n for n, _, _, _ in gen_kernels.kernels()
                             if n.startswith("gem") and n.endswith(("_dp2", "_load"))
                             and not n.startswith(("gemm_f32", "gemv_f32"))]
    print("| Kernel | Loads per block iteration (instruction x words) | Words per weight-token |"
          " (sy) | (ss) | Issue slots per weight-token | Issue ceiling, G weight-tokens/s |")
    print("|---|---|---|---|---|---|---|")
    for name in names:
        n = numbers(name)
        print("| `%s` | %s | %.3f | %d | %d | %.2f | %.0f |" % (
            name, n["loads"], n["words"], n["sy"], n["ss"], n["slots"], n["ceiling"]))


if __name__ == "__main__":
    main()
