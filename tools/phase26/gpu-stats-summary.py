#!/usr/bin/env python3
"""Print one short block per --gpu-stats file: per phase the wall time, the
operations by thread time, and the GPU's totals."""
import json
import os
import sys

for path in sys.argv[1:]:
    with open(path) as f:
        stats = json.load(f)
    for phase in stats["phases"]:
        total = lambda key: sum(r[key] for r in phase["gpu"])
        print(
            f"{os.path.basename(path)[:-5]} {phase['phase']}: "
            f"{phase['wall_ms']:.0f} ms, {phase['tokens']} tokens"
        )
        if phase["gpu"]:
            print(
                f"  gpu busy {total('gpu_busy_ms'):.0f} ms, finish wait "
                f"{total('finish_wait_ms'):.0f} ms, idle {total('gpu_idle_ms'):.0f} ms, "
                f"submissions {total('submissions')}"
            )
        if "rss_bytes" in phase:
            gpu = stats["gpu"]
            print(
                f"  resident {phase['rss_bytes'] / 1e6:.0f} MB (file "
                f"{phase['rss_file_bytes'] / 1e6:.0f}), GPU weights "
                f"{gpu['weight_bytes'] / 1e6:.0f} MB {gpu['ternary']}, file bytes left "
                f"to the GPU {gpu['file_bytes_dropped'] / 1e6:.0f} MB"
            )
        ops = sorted(phase["ops"], key=lambda o: -o["thread_ms"])[:6]
        print("  " + ", ".join(f"{o['op']} {o['thread_ms']:.0f}" for o in ops))
