#!/usr/bin/env python3
"""Interprets the hand-written marker probe on the host, fiber by fiber, and
compares every word with the committed vectors. It also checks what the
assembler does not: three delay slots before a result is read, (sy) before a
loaded register, (ss) before overwriting a register a store reads, and that the
packaged listing is the source. Its dp2acc is the parity rule as measured, read
from the simulated register file, so it says nothing new about the hardware.
Needs no Mesa and no device."""
import pathlib
import re
import sys

TOOL = pathlib.Path(__file__).resolve().parent.parent
sys.path[:0] = [str(TOOL / "side"), str(TOOL / "tests"), str(TOOL)]
import gen_probe_regs as gen  # noqa: E402
import host_exec  # noqa: E402
from check_artifacts import instructions  # noqa: E402

X, M, Y = 1 << 32, 2 << 32, 3 << 32  # stand-in buffer addresses


def regid(name):
    number, comp = name[1:].split(".")
    return 4 * int(number) + "xyzw".index(comp)


def lines(text):
    return [l.strip() for l in text.splitlines() if l.strip() and l.strip()[0] not in ";@"]


def run(code, x, m, y_len, fiber):
    """Executes one fiber; returns {index: word} of its stores."""
    consts = [0, 1, 0, 2, 0, 3]  # x, m, y as low and high words
    r = {48: fiber}  # r12.x
    ready, loading, stored = {}, set(), set()
    out, slot = {}, 0
    for line in code:
        sync = set(re.findall(r"\((sy|ss)\)", line))
        repeat = re.search(r"\(rpt(\d)\)", line)
        body = re.sub(r"\([a-z0-9]+\)", "", line)
        op, _, rest = body.partition(" ")
        args = [a.strip() for a in rest.split(",")]
        if "sy" in sync:
            loading.clear()
        if "ss" in sync:
            stored.clear()

        def read(n, count=1):
            for k in range(n, n + count):
                assert ready.get(k, 0) <= slot, "no delay slots: %s" % line
                assert k not in loading, "no (sy): %s" % line
            return [r[k] for k in range(n, n + count)]

        def value(a):
            if a[0] == "r":
                return read(regid(a))[0]
            if a[0] == "c":
                number, comp = a[1:].split(".")
                return consts[4 * int(number) + "xyzw".index(comp)]
            return int(a, 0)

        def write(n, v, latency=3):
            assert n not in stored, "no (ss) after a store: %s" % line
            r[n], ready[n] = v & 0xffffffff, slot + 1 + latency

        def address():
            base, off = re.search(r"g\[(\S+)\+\((\S+?)<<2\)", body).groups()
            low, high = read(regid(base), 2)
            return (high << 32 | low) + 4 * read(regid(off))[0]

        if op == "mov.u32u32":
            write(regid(args[0]), value(args[1]))
        elif op in ("add.u", "shl.b"):
            a, b = value(args[1]), value(args[2])
            write(regid(args[0]), a + b if op == "add.u" else a << b)
        elif op.startswith("dp2acc.mixed."):
            a, b, acc = (value(v) for v in args[1:])
            n = [regid(v) for v in args[1:]]
            if len({k & 1 for k in n}) == 1:  # the rule: hr<n> instead of src3
                acc = read(n[2] // 2)[0] >> (16 * (n[2] & 1)) & 0xffff
            write(regid(args[0]), acc + gen.half(a, b, op.endswith("high")))
        elif op == "ldg.a.u32":
            at, count = address(), int(body.rsplit(",", 1)[1])
            data = x if at >> 32 == X >> 32 else m
            for k in range(count):
                n = regid(args[0]) + k
                write(n, data[(at & 0xffffffff) // 4 + k], 0)
                loading.add(n)
        elif op == "stg.a.u32":
            at = address()
            src = regid(args[-2])
            assert at >> 32 == Y >> 32 and (at & 0xffffffff) // 4 < y_len, "store out of bounds"
            out[(at & 0xffffffff) // 4] = read(src)[0]
            stored.add(src)
        else:
            assert op in ("nop", "end"), "unknown: %s" % line
        slot += 1 + (int(repeat.group(1)) if repeat else 0)
    return out


def main():
    errors = 0
    for k in gen.manifest():
        name = k["name"]
        source = (TOOL / "side/ir3" / (name + ".ir3")).read_text()
        listing = [body for _, body in instructions((TOOL / "artifacts" / (name + ".asm")).read_text())]
        plain = [re.sub(r"^(\([a-z0-9]+\))+", "", l).strip() for l in lines(source)]
        # The disassembler pads nothing after end but the alignment nops.
        if listing[:len(plain)] != plain or set(listing[len(plain):]) - {"nop"}:
            first = next((i for i, (a, b) in enumerate(zip(listing, plain)) if a != b), None)
            print("%s: listing differs from the source at %s" % (name, first))
            errors += 1
        case = host_exec.read_vectors(host_exec.VECTORS / (name + ".bmtv"))[0]
        (_, x, _), (_, m, _), (size, _, expected) = case["buffers"]
        got = {}
        for fiber in range(gen.FIBERS):
            stores = run(lines(source), x, m, size, fiber)
            assert not set(stores) & set(got), "two stores to one word"
            got.update(stores)
        wrong = sum(got.get(i) != want for i, want in enumerate(expected))
        print("%s: %d words, %d differ" % (name, size, wrong))
        errors += wrong != 0
    return bool(errors)


if __name__ == "__main__":
    sys.exit(main())
