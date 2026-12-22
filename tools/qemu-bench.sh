#!/usr/bin/env bash
# Headless QEMU benchmark: runs `bmllm.mode=bench` on the embedded model,
# extracts the schema-v2 JSON between BMLLM-JSON-BEGIN / BMLLM-JSON-END and saves
# it under benchmarks/results/emulated/. The boot image SHA-256 is passed to the
# kernel and recorded in the schema-v2 provenance block.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "qemu-bench: qemu-system-aarch64 not found" >&2
    exit 2
fi

model="${BMLLM_MODEL_PATH:-models/stories15M-q4_0.gguf}"
if [ ! -f "$model" ]; then
    tools/models/fetch.sh
fi
export BMLLM_MODEL_PATH="$model"

img=$("$root/kernel/mkimage.sh" --features embed-model | tail -n 1)
img_sha=$(python3 - "$img" <<'PYHASH'
import hashlib, sys
h = hashlib.sha256()
with open(sys.argv[1], "rb") as fh:
    for chunk in iter(lambda: fh.read(1 << 20), b""):
        h.update(chunk)
print(h.hexdigest())
PYHASH
)
out_dir="${BMLLM_QEMU_OUT_DIR:-benchmarks/results/emulated}"
mkdir -p target "$out_dir"
log="${BMLLM_QEMU_LOG:-target/qemu-bench.log}"
timeout_secs="${BMLLM_QEMU_TIMEOUT:-300}"
smp="${BMLLM_QEMU_SMP:-4}"
prompt="${BMLLM_BENCH_PROMPT:-32}"
gen="${BMLLM_BENCH_GEN:-16}"
warmup="${BMLLM_BENCH_WARMUP:-1}"
runs="${BMLLM_BENCH_RUNS:-2}"
ctx="${BMLLM_BENCH_CTX:-0}"
append="bmllm.mode=bench bmllm.thermal=allow-nosensor bmllm.boot_image_sha256=$img_sha bmllm.bench.prompt=$prompt bmllm.bench.gen=$gen bmllm.bench.warmup=$warmup bmllm.bench.runs=$runs bmllm.bench.ctx=$ctx"
if [ -n "${BMLLM_BENCH_EXTRA_ARGS:-}" ]; then
    append="$append ${BMLLM_BENCH_EXTRA_ARGS}"
fi

qemu=(qemu-system-aarch64 -M virt,gic-version=3 -cpu cortex-a76 -smp "$smp" -m 2G
    -nographic -kernel "$img" -append "$append")
if [ -n "${BMLLM_DISK_IMAGE:-}" ]; then
    if [ ! -f "$BMLLM_DISK_IMAGE" ]; then
        echo "qemu-bench: BMLLM_DISK_IMAGE not found: $BMLLM_DISK_IMAGE" >&2
        exit 2
    fi
    qemu+=(-global virtio-mmio.force-legacy=false
        -drive "if=none,file=$BMLLM_DISK_IMAGE,format=raw,id=d0"
        -device virtio-blk-device,drive=d0)
fi

set +e
if command -v timeout >/dev/null 2>&1; then
    timeout "$timeout_secs" "${qemu[@]}" </dev/null >"$log" 2>&1
    rc=$?
else
    python3 - "$log" "$timeout_secs" "${qemu[@]}" <<'PY'
import subprocess, sys
log_path, timeout, cmd = sys.argv[1], float(sys.argv[2]), sys.argv[3:]
try:
    r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, timeout=timeout)
    open(log_path, "wb").write(r.stdout + r.stderr)
    sys.exit(r.returncode)
except subprocess.TimeoutExpired as e:
    open(log_path, "wb").write((e.stdout or b"") + (e.stderr or b""))
    sys.exit(124)
PY
    rc=$?
fi
set -e

model_base=$(basename "$model")
model_base="${model_base%.gguf}"
# H-A12: never rewrite a tracked result; every run gets a fresh timestamped
# file (PID suffix disambiguates two runs in the same second).
timestamp=$(date -u +%Y%m%dT%H%M%SZ)
out="$out_dir/qemu-virt-${model_base}-${timestamp}-$$.json"

if ! python3 - "$log" "$rc" "$out" "$img_sha" <<'PY'
import json, re, sys

log_path, rc, out_path, img_sha = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4]
text = open(log_path, encoding="utf-8", errors="replace").read()
if rc != 0:
    raise SystemExit(f"qemu-bench: QEMU exited {rc}\n{text[-3000:]}")
m = re.search(r"^BMLLM-JSON-BEGIN\r?\n(.*?)\r?\nBMLLM-JSON-END\s*$", text, re.M | re.S)
if not m:
    raise SystemExit(f"qemu-bench: JSON markers not found in {log_path}\n{text[-3000:]}")
raw = m.group(1).strip()
record = json.loads(raw)
if record.get("schema_version") != 2:
    raise SystemExit(f"qemu-bench: unexpected schema_version {record.get('schema_version')}")
prov = record.get("provenance")
if not isinstance(prov, dict):
    raise SystemExit("qemu-bench: schema-v2 record is missing provenance")
prov["boot_image_sha256"] = {"status": "measured", "value": img_sha}
if record.get("boot_env") != "qemu-virt":
    raise SystemExit(f"qemu-bench: unexpected boot_env {record.get('boot_env')!r}")
if record.get("evidence") != "emulated":
    raise SystemExit(f"qemu-bench: unexpected evidence {record.get('evidence')!r}")
with open(out_path, "w", encoding="utf-8") as f:
    f.write(json.dumps(record, separators=(",", ":")) + "\n")
for line in text.splitlines():
    if line.startswith(("BMLLM: mode=bench", "BMLLM: BENCH ", "BMLLM: PROFILE ")):
        print(line)
print(f"qemu-bench: wrote {out_path} (schema v2, {len(record.get('runs', []))} measured runs, backend={record.get('backend')}, evidence=emulated, boot_image_sha256={img_sha[:12]}...)")
PY
then
    echo "qemu-bench: FAIL (log: $log)" >&2
    exit 1
fi
