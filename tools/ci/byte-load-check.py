#!/usr/bin/env python3
"""Finds byte-load chains in an AArch64 bare-metal image.

`aarch64-unknown-none` builds with `+strict-align`: a load the compiler cannot
prove aligned becomes single-byte loads merged with shifts. In a kernel that
costs several times its arithmetic, and no host build shows it.

A "merge" is an instruction that joins a byte just loaded by LDRB into a wider
value (`ORR .., LSL #8/16/24/..` or `BFI`), a lane insert of such a byte, or an
LD1 of a single byte into a vector lane.
The check fails if any function of the kernel modules has one.

usage: byte-load-check.py ELF            fail on a merge in a kernel
       byte-load-check.py ELF --all      list every function with merges
"""
import os
import re
import shutil
import subprocess
import sys

# Functions that must be free of merges: everything in the optimized backend,
# free functions and `Backend` methods alike.
KERNELS = re.compile(r"backend_aarch64(::|\.\.)")
# Kernels the check must find, so that a change of symbol names cannot make it
# pass by looking at nothing.
EXPECT = ["ternary::inter_", "ternary::tiled_", "kquant_low::", "neon::matmul_"]

LOAD = re.compile(r"^ldu?rb$")
DEST = re.compile(r"^\s*([wx])(\d+)\b")


def objdump():
    found = shutil.which("llvm-objdump")
    if found:
        return [found]
    root = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    for base, _, files in os.walk(os.path.join(root, "lib", "rustlib")):
        if "llvm-objdump" in files:
            return [os.path.join(base, "llvm-objdump")]
    if shutil.which("xcrun"):
        return ["xcrun", "llvm-objdump"]
    sys.exit("byte-load-check: no llvm-objdump (rustup component add llvm-tools)")


def functions(elf):
    args = objdump() + ["-d", "--no-show-raw-insn", "--demangle", elf]
    name, body = None, []
    for line in subprocess.check_output(args, text=True).splitlines():
        head = re.match(r"^[0-9a-f]+ <(.*)>:$", line)
        if head:
            if name:
                yield name, body
            name, body = head.group(1), []
            continue
        ins = re.match(r"^\s*[0-9a-f]+:\s+(\S+)\s*(.*)$", line)
        if ins:
            body.append((ins.group(1), ins.group(2).split("//")[0].strip()))
    if name:
        yield name, body


def count(body):
    """(merges, byte loads, instructions) of one function."""
    fresh = set()  # register numbers last written by a byte load
    merges = loads = 0
    for op, args in body:
        regs = [n for _, n in re.findall(r"\b([wx])(\d+)\b", args)]
        dest = DEST.match(args)
        if LOAD.match(op):
            loads += 1
            if dest:
                fresh.add(dest.group(2))
            continue
        joined = False
        if (op == "orr" and re.search(r"lsl #(8|16|24|32|40|48|56)$", args)) or op == "bfi":
            joined = any(r in fresh for r in regs[1:])
        if re.match(r"^(mov|ins)\.b$", op) or (op in ("mov", "ins") and ".b[" in args):
            joined = any(r in fresh for r in regs)
        # A byte loaded straight into a vector lane: `ld1 {v0.b}[3]`.
        if op == "ld1" and re.search(r"\.b \}\[", args):
            joined = True
        merges += joined
        if dest and not op.startswith(("st", "cmp", "cmn", "tst", "cb", "tb")):
            # A merged value still counts as made of loaded bytes.
            fresh.add(dest.group(2)) if joined else fresh.discard(dest.group(2))
    return merges, loads, len(body)


def main(argv):
    if len(argv) not in (2, 3) or (len(argv) == 3 and argv[2] != "--all"):
        sys.exit(__doc__.split("usage:")[1])
    listing = len(argv) == 3
    seen, bad, rows = set(), [], []
    for name, body in functions(argv[1]):
        merges, loads, size = count(body)
        kernel = KERNELS.search(name) is not None
        if kernel:
            seen.update(e for e in EXPECT if e in name)
        if merges:
            rows.append((merges, loads, size, name))
            if kernel:
                bad.append((merges, loads, size, name))
    if listing:
        print("merges byte_loads instructions function")
        for row in sorted(rows, reverse=True):
            print("%6d %10d %12d %s" % row)
        return 0
    missing = [e for e in EXPECT if e not in seen]
    if missing:
        print("byte-load-check: FAIL: kernels not found in the image:", ", ".join(missing))
        return 1
    for merges, loads, size, name in sorted(bad, reverse=True):
        print(f"byte-load-check: {merges} merges, {loads} byte loads: {name}")
    if bad:
        print(f"byte-load-check: FAIL: {len(bad)} kernel functions assemble values from bytes")
        return 1
    print("byte-load-check: PASS: no kernel assembles a value from byte loads")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
