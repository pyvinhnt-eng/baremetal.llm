#!/usr/bin/env python3
"""Summarise `bmprof` lines from Android or bare metal (docs/phase27/PROFILING.md).

    profile-summary.py FILE... [--layers]

Give a run's profile (or a serial log) and, if there is one, the output of
`profile-mem` / `bmllm.mode=membench` from the same system.
"""

import sys
from collections import defaultdict


def parse(paths):
    lines = []
    for path in paths:
        with open(path, errors="replace") as f:
            for text in f:
                at = text.find("bmprof ")
                if at < 0:
                    continue
                words = text[at:].split()
                fields = dict(w.split("=", 1) for w in words[2:] if "=" in w)
                lines.append((words[1], fields))
    return lines


def n(fields, key):
    return int(fields.get(key, 0))


# The parts of the calling thread's time. They do not overlap.
PARTS = [
    "GPU: submit (activations, commands)",
    "CPU rows beside the GPU",
    "waiting for the GPU after the CPU",
    "reading back and the rest of the wait",
    "GPU whole calls",
    "CPU matmuls",
    "other CPU operations",
    "outside the backend (the rest)",
]


def parts_of(op):
    """One `op` line's time by part, in ns."""
    out = defaultdict(int)
    if n(op, "start_ns") or n(op, "finish_ns"):
        wait = min(n(op, "wait_ns"), n(op, "finish_ns"))
        out[PARTS[0]] += n(op, "start_ns")
        # The CPU's pool round lies within `beside`.
        out[PARTS[1]] += max(n(op, "beside_ns"), n(op, "wall_ns"))
        out[PARTS[2]] += wait
        out[PARTS[3]] += n(op, "finish_ns") - wait
    elif n(op, "whole_ns"):
        out[PARTS[4]] += n(op, "whole_ns")
        out[PARTS[5]] += n(op, "wall_ns")
    elif op.get("type", "-") != "-":
        out[PARTS[5]] += n(op, "wall_ns")
    else:
        out[PARTS[6]] += n(op, "wall_ns")
    return out


def bound(op):
    """What the time of a matmul was spent on."""
    if n(op, "beside_ns") == 0:
        return "CPU" if not n(op, "whole_ns") else "GPU"
    return "GPU" if n(op, "wait_ns") > n(op, "idle_ns") else "CPU"


def table(rows, header):
    widths = [max(len(str(r[i])) for r in rows + [header]) for i in range(len(header))]
    for r in [header] + rows:
        print("  " + "  ".join(str(v).rjust(w) if i else str(v).ljust(w)
                             for i, (v, w) in enumerate(zip(r, widths))))


def phase_report(phase, info, ops, mem, layers):
    tokens = max(n(info, "tokens"), 1)
    wall = n(info, "wall_ns")
    ms = lambda ns: f"{ns / tokens / 1e6:.2f}"
    total = defaultdict(int)
    for op in ops:
        for part, ns in parts_of(op).items():
            total[part] += ns
    total[PARTS[7]] = max(wall - sum(total.values()), 0)
    print(f"\n{phase}: {info.get('tokens')} tokens, {ms(wall)} ms a token")
    rows = [[p, ms(total[p]), f"{100 * total[p] / max(wall, 1):.0f}%"]
            for p in PARTS if total[p]]
    table(rows, ["part of the calling thread's time", "ms/token", "share"])

    gpu = defaultdict(int)
    for op in ops:
        for k in ("busy_ns", "wait_ns", "idle_ns", "command_ns", "submit_ns",
                  "write_ns", "read_ns", "repack_ns", "sibling_ns", "heat_ns",
                  "submissions"):
            gpu[k] += n(op, k)
    if gpu["submissions"]:
        print("  GPU counters, ms a token (they overlap the CPU's rows):")
        print("    " + ", ".join(f"{k[:-3]} {ms(gpu[k])}" for k in gpu if k.endswith("_ns")))
        print(f"    submissions a token {gpu['submissions'] / tokens:.1f}, "
              f"submit-to-completion less busy {ms(max(gpu['submit_ns'] - gpu['busy_ns'], 0))} ms")

    kinds = defaultdict(lambda: [0, 0, 0])
    for op in ops:
        if op.get("type", "-") == "-":
            key = (op["name"], "-", "CPU")
        else:
            name = "output head" if op["name"] in ("output", "token_embd") else op["name"]
            key = (name, op["type"], bound(op))
        kinds[key][0] += sum(parts_of(op).values())
        kinds[key][1] += n(op, "bytes")
        kinds[key][2] += n(op, "beside_ns") or n(op, "wall_ns")
    rows = []
    for (name, ty, by), (ns, size, cpu_ns) in sorted(kinds.items(), key=lambda kv: -kv[1][0])[:20]:
        rate = f"{size / cpu_ns:.1f}" if size and cpu_ns else "-"
        rows.append([f"{name} {ty}", by, ms(ns), rate])
    print("  by operation, all layers:")
    table(rows, ["operation", "bound by", "ms/token", "CPU asks GB/s"])

    if layers:
        per = defaultdict(lambda: defaultdict(int))
        for op in ops:
            for part, ns in parts_of(op).items():
                per[int(op["layer"])][part] += ns
        rows = [[str(layer)] + [ms(per[layer][p]) for p in PARTS[:7]] for layer in sorted(per)]
        print("  by layer (-1: none), ms a token:")
        table(rows, ["layer"] + [p.split(" (")[0] for p in PARTS[:7]])

    read = mem.get(("cpu", "read"))
    both = mem.get(("both", "read", "read"))
    if read and both and total[PARTS[1]]:
        slowed = n(both, "cpu_mb_s") / max(n(read, "mb_s"), 1)
        print(f"  ESTIMATE, shared memory: CPU reads run at {100 * slowed:.0f}% beside GPU reads; "
              f"if the CPU rows are memory-bound, {ms(total[PARTS[1]] * (1 - min(slowed, 1)))} "
              "ms a token of them is the GPU's share of the memory.")


def main():
    args = [a for a in sys.argv[1:] if a != "--layers"]
    layers = len(args) != len(sys.argv) - 1
    if not args:
        sys.exit(__doc__)
    lines = parse(args)
    if not lines:
        sys.exit("no bmprof lines")
    mem = {}
    for kind, f in lines:
        if kind == "mem":
            key = (f["who"], f["what"]) + ((f["gpu_what"],) if "gpu_what" in f else ())
            mem[key] = f
    for kind, f in lines:
        if kind == "run":
            print("run:", " ".join(f"{k}={v}" for k, v in f.items()))
    if mem:
        print("\nmemory, MB/s (million bytes):")
        rows = []
        for key, f in mem.items():
            value = f.get("mb_s") or f"CPU {f.get('cpu_mb_s')}, GPU {f.get('gpu_mb_s')}"
            rows.append([" ".join(key), value])
        table(rows, ["who, what (GPU kernel)", "MB/s"])
    sync = [[f["what"], f["state"], f"{n(f, 'median_ns') / 1000:.1f}",
             f"{n(f, 'max_ns') / 1000:.1f}"] for k, f in lines if k == "sync"]
    if sync:
        print("\nsynchronisation, microseconds:")
        table(sync, ["what", "state", "median", "max"])
    phases = {f["phase"]: f for k, f in lines if k == "phase"}
    for phase, info in phases.items():
        ops = [f for k, f in lines if k == "op" and f["phase"] == phase]
        phase_report(phase, info, ops, mem, layers)


if __name__ == "__main__":
    main()
