#!/usr/bin/env bash
# Phase 18 B lifecycle check (EMULATED QEMU): repeatedly load/drop a disk model
# through the TUI catalogue host and assert heap free bytes return to baseline
# after every switch (no leaked model bytes, Model norms or session/KV).
#
# usage: tools/qemu-disk-lifecycle.sh   (EMULATED; needs qemu-system-aarch64)
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
command -v qemu-system-aarch64 >/dev/null || { echo "SKIP: qemu-system-aarch64 not found"; exit 0; }

disk_model="${BMLLM_LIFECYCLE_MODEL:-models/stories260K-q4_0.gguf}"
[ -f "$disk_model" ] || { echo "SKIP: $disk_model missing"; exit 0; }

work="$root/target/qemu-disk-lifecycle"
rm -rf "$work"
mkdir -p "$work"
sha="$work/model.gguf.sha256"
if command -v sha256sum >/dev/null; then sum=$(sha256sum "$disk_model" | awk '{print $1}'); else sum=$(shasum -a 256 "$disk_model" | awk '{print $1}'); fi
printf '%s  models/lifecycle.gguf\n' "$sum" > "$sha"
image="$work/disk.raw"
tools/mkdisk.sh "$image" --size-mib "${BMLLM_LIFECYCLE_DISK_MIB:-40}" \
  --add "$disk_model" models/lifecycle.gguf \
  --add "$sha" models/lifecycle.gguf.sha256 >/dev/null

img=$(kernel/mkimage.sh | tail -n 1)
log="$work/qemu.log"
iterations="${BMLLM_LIFECYCLE_ITERATIONS:-4}"
python3 - "$log" "$image" "$img" "$iterations" "${BMLLM_QEMU_TIMEOUT:-300}" <<'PY'
import subprocess, sys
log_path, image, img, iterations, timeout = sys.argv[1:6]
cmd = [
    "qemu-system-aarch64", "-M", "virt,gic-version=3", "-cpu", "cortex-a76",
    "-smp", "4", "-m", "2G", "-nographic", "-kernel", img,
    "-global", "virtio-mmio.force-legacy=false",
    "-drive", f"if=none,file={image},format=raw,id=d0",
    "-device", "virtio-blk-device,drive=d0",
    "-append",
    f"bmllm.mode=tui bmllm.thermal=allow-nosensor bmllm.tui_model_switch_test={iterations}",
]
try:
    r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, timeout=float(timeout))
    out = r.stdout + r.stderr
except subprocess.TimeoutExpired as e:
    out = (e.stdout or b"") + (e.stderr or b"")
open(log_path, "wb").write(out)
PY

if ! grep -a -q "BMLLM: STORAGE fs=fat32" "$log"; then
  echo "FAIL: disk was not mounted via fs-mount (see $log)" >&2
  tail -n 40 "$log" >&2 || true
  exit 1
fi
if ! grep -a -q "BMLLM: TUI MODEL_SWITCH_TEST PASS" "$log"; then
  echo "FAIL: model switch lifecycle check did not pass (see $log)" >&2
  grep -a "MODEL_SWITCH_TEST\|STORAGE\|MODEL_SOURCE" "$log" >&2 || tail -n 40 "$log" >&2 || true
  exit 1
fi
python3 - "$log" "$iterations" <<'PY'
import re, sys
log_path, want_iterations = sys.argv[1], int(sys.argv[2])
text = open(log_path, "rb").read().decode("utf-8", "replace")
iters = re.findall(
    r"MODEL_SWITCH_TEST iter=(\d+) .*?live=(\d+) live_baseline=(\d+) heap_lost=(\d+)", text
)
if len(iters) != want_iterations:
    print(f"FAIL: expected {want_iterations} iteration lines, saw {len(iters)}", file=sys.stderr)
    sys.exit(1)
for n, live, baseline, lost in iters:
    if lost != "0":
        print(f"FAIL: iteration {n} heap_lost={lost} (free-list table overflow)", file=sys.stderr)
        sys.exit(1)
    if live != baseline:
        print(
            f"FAIL: iteration {n} live={live} != baseline={baseline}",
            file=sys.stderr,
        )
        sys.exit(1)
m = re.search(
    r"MODEL_SWITCH_TEST summary .*?live_baseline=(\d+) live_final=(\d+) heap_lost=(\d+) ok=(true|false)",
    text,
)
if not m or m.group(1) != m.group(2) or m.group(3) != "0" or m.group(4) != "true":
    print("FAIL: lifecycle summary missing or live bytes did not return to baseline", file=sys.stderr)
    sys.exit(1)
PY
grep -a "MODEL_SWITCH_TEST" "$log"
echo "qemu-disk-lifecycle: PASS ($iterations load/drop cycles returned heap live bytes exactly to baseline; free-list drift bounded in kernel selftest)"
