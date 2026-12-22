#!/usr/bin/env bash
# K4 QEMU acceptance for the OUNPU-enabled bare-metal variant image.
# Boots stories15M-f32 on the default CPU image and the variant image with
# explicit `bmllm.accel=ounpu-f32`, then checks token parity, max logit diff,
# per-backend counters, zero fallbacks, post-detach heap baseline, zero decode
# allocations and PROFILE/TIMINGS provenance. Not part of tools/verify.sh.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "qemu-ounpu: qemu-system-aarch64 not found" >&2
    exit 2
fi

model="${BMLLM_OU_UNPU_MODEL:-models/stories15M-f32.gguf}"
if [ ! -f "$model" ]; then
    echo "qemu-ounpu: model not found: $model (run tools/models/fetch.sh)" >&2
    exit 2
fi
export BMLLM_MODEL_PATH="$model"

cpu_img=$("$root/kernel/mkimage.sh" --features embed-model | tail -n 1)
variant_img=$("$root/integrations/ounpu-kernel/mkimage-variant.sh" --features embed-model | tail -n 1)
mkdir -p target
cpu_log="target/qemu-ounpu-cpu.log"
accel_log="target/qemu-ounpu-accel.log"
compare_log="target/qemu-ounpu-compare.log"
timeout_secs="${BMLLM_QEMU_TIMEOUT:-600}"

run_qemu() {
    local img="$1" log="$2" append_args="$3"
    local qemu=(qemu-system-aarch64 -M virt,gic-version=3 -cpu cortex-a76
        -smp 4 -m 2G -nographic -kernel "$img"
        -append "$append_args")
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
    return "$rc"
}

cpu_rc=0
run_qemu "$cpu_img" "$cpu_log" "bmllm.mode=infer bmllm.thermal=allow-nosensor" || cpu_rc=$?
accel_rc=0
run_qemu "$variant_img" "$accel_log" "bmllm.mode=infer bmllm.thermal=allow-nosensor bmllm.accel=ounpu-f32" || accel_rc=$?
compare_rc=0
run_qemu "$variant_img" "$compare_log" "bmllm.mode=infer bmllm.thermal=allow-nosensor bmllm.accel=ounpu-f32 bmllm.accel.compare=1" || compare_rc=$?

if ! python3 - "$cpu_log" "$cpu_rc" "$accel_log" "$accel_rc" "$compare_log" "$compare_rc" "$model" <<'PY'
import json
import math
import os
import re
import sys

cpu_path, cpu_rc, accel_path, accel_rc, compare_path, compare_rc, model = sys.argv[1:8]
cpu_rc, accel_rc, compare_rc = int(cpu_rc), int(accel_rc), int(compare_rc)


def read(path):
    return open(path, encoding="utf-8", errors="replace").read()


def fail(msg):
    print(f"FAIL: {msg}")
    sys.exit(1)


def tokens(text, label):
    m = re.search(r"^BMLLM: TOKENS ([0-9,]+)\s*$", text, re.M)
    if not m:
        fail(f"{label}: missing BMLLM: TOKENS")
    return [int(x) for x in m.group(1).split(",")]


def kv_line(text, prefix, label):
    m = re.search(r"^" + re.escape(prefix) + r" (.*)$", text, re.M)
    if not m:
        fail(f"{label}: missing {prefix}")
    fields = re.findall(r'([A-Za-z0-9_]+)=("([^"]*)"|([^ ]+))', m.group(1))
    out = {}
    for k, _raw, quoted, bare in fields:
        out[k] = quoted if quoted else bare
    return out


cpu_text = read(cpu_path)
accel_text = read(accel_path)
compare_text = read(compare_path)

for label, rc, text in (
    ("cpu", cpu_rc, cpu_text),
    ("accel", accel_rc, accel_text),
    ("compare", compare_rc, compare_text),
):
    if rc != 0:
        fail(f"{label}: QEMU exit {rc}")
    if "BMLLM: INFER PASS" not in text:
        fail(f"{label}: missing BMLLM: INFER PASS")
    if "BMLLM: PANIC" in text or "BMLLM: EXCEPTION" in text:
        fail(f"{label}: kernel panic/exception in log")

cpu_tokens = tokens(cpu_text, "cpu")
accel_tokens = tokens(accel_text, "accel")
if len(cpu_tokens) != 64 or len(accel_tokens) != 64:
    fail(f"token lengths cpu={len(cpu_tokens)} accel={len(accel_tokens)} (expected 64)")
matched = sum(1 for a, b in zip(cpu_tokens, accel_tokens) if a == b)
if matched != 64 or cpu_tokens != accel_tokens:
    first = next((i for i, (a, b) in enumerate(zip(cpu_tokens, accel_tokens)) if a != b), -1)
    fail(f"tokens differ: matched={matched}/64 first_mismatch={first}")
print(f"qemu-ounpu: tokens matched={matched}/64")

attach = kv_line(accel_text, "BMLLM: ACCEL", "accel")
if attach.get("status") != "attached":
    fail(f"accel status is not attached: {attach}")
if attach.get("backend") != "ounpu-cpu-adapter":
    fail(f"unexpected backend provenance: {attach.get('backend')}")
if attach.get("kernel") != "ounpu-cpu-kernels::gemm::matmul_f32_prepared":
    fail(f"unexpected kernel provenance: {attach.get('kernel')}")
prepared_weights = int(attach["prepared_weights"])
prepared_bytes = int(attach["prepared_weight_bytes"])
model_base = os.path.basename(model)
if model_base == "stories15M-f32.gguf":
    if prepared_weights != 43 or prepared_bytes != 60751872:
        fail(
            f"stories15M prepared weights={prepared_weights} bytes={prepared_bytes}, "
            "expected 43 / 60751872"
        )
elif model_base == "stories260K-f32.gguf":
    if prepared_weights != 36 or prepared_bytes != 1047552:
        fail(
            f"stories260K prepared weights={prepared_weights} bytes={prepared_bytes}, "
            "expected 36 / 1047552"
        )

report = kv_line(accel_text, "BMLLM: ACCEL_REPORT", "accel")
checks = {
    "backend_id": ("1", "attached backend id"),
    "fallback_total": ("0", "fallback total"),
    "schedule_fallback_nodes": ("0", "scheduled fallback nodes"),
    "timeouts": ("0", "timeouts"),
    "poison_events": ("0", "poison events"),
}
for key, (want, desc) in checks.items():
    if report.get(key) != want:
        fail(f"{desc}: {key}={report.get(key)} expected {want}")
if report.get("accel_matmul") != report.get("logical_matmul"):
    fail(
        f"logical matmuls not all on backend 1: accel={report.get('accel_matmul')} "
        f"logical={report.get('logical_matmul')}"
    )
if report.get("cpu_matmul") != "0":
    fail(f"CPU ran matmuls: cpu_matmul={report.get('cpu_matmul')}")
if int(report.get("accel_nodes", "0")) <= 0:
    fail("no projection nodes on accelerator (accel_nodes=0)")
if int(report.get("cpu_nodes", "0")) <= 0:
    fail("no non-projection nodes on CPU (cpu_nodes=0)")
if report.get("executed_nodes") != report.get("placed_nodes"):
    fail("executed_nodes != placed_nodes")

alloc = kv_line(accel_text, "BMLLM: ACCEL_ALLOC", "accel")
if alloc.get("decode_alloc_calls") != "0" or alloc.get("decode_allocated_bytes") != "0":
    fail(
        f"steady-state decode allocated: calls={alloc.get('decode_alloc_calls')} "
        f"bytes={alloc.get('decode_allocated_bytes')}"
    )
if int(alloc.get("decode_steps", "0")) <= 0:
    fail("no decode steps recorded")

detach = kv_line(accel_text, "BMLLM: ACCEL_DETACH", "accel")
if detach.get("outcome") != "released":
    fail(f"detach outcome={detach.get('outcome')}")
if detach.get("heap_baseline") != "ok":
    fail(f"heap baseline check failed: {detach}")
if int(detach["freed_handles"]) != prepared_weights + 2:
    fail(f"freed_handles={detach['freed_handles']} expected {prepared_weights + 2}")
if detach.get("released_bytes") != attach.get("total_charged_bytes"):
    fail(
        f"released_bytes={detach.get('released_bytes')} expected "
        f"{attach.get('total_charged_bytes')}"
    )
if detach.get("live_after") != detach.get("baseline_live"):
    fail(f"live_after={detach.get('live_after')} baseline_live={detach.get('baseline_live')}")
if detach.get("free_after") != detach.get("baseline_free"):
    fail(f"free_after={detach.get('free_after')} baseline_free={detach.get('baseline_free')}")
if detach.get("lost_bytes") != "0":
    fail(f"lost_bytes={detach.get('lost_bytes')}")
if detach.get("backend_buffers_after") != "0":
    fail(f"backend_buffers_after={detach.get('backend_buffers_after')}")
print(
    "qemu-ounpu: counters backend_id=1 accel_nodes=%s cpu_nodes=%s "
    "accel_matmul=%s/%s cpu_matmul=0 fallbacks=0 timeouts=0 poisons=0"
    % (
        report["accel_nodes"],
        report["cpu_nodes"],
        report["accel_matmul"],
        report["logical_matmul"],
    )
)
print(
    "qemu-ounpu: detach outcome=released freed_handles=%s baseline_live=%s "
    "live_after=%s baseline_free=%s free_after=%s heap_baseline=ok"
    % (
        detach["freed_handles"],
        detach["baseline_live"],
        detach["live_after"],
        detach["baseline_free"],
        detach["free_after"],
    )
)

# PROFILE/TIMINGS provenance (default CPU log must stay clean).
timings = re.search(r"^BMLLM: TIMINGS (.*)$", accel_text, re.M)
if not timings:
    fail("accel: missing BMLLM: TIMINGS")
for needle in (
    'accel_backend="ounpu-cpu-adapter"',
    'accel_kernel="ounpu-cpu-kernels::gemm::matmul_f32_prepared"',
    "accel_fallbacks=0",
    "accel_timeouts=0",
    "accel_poisons=0",
):
    if needle not in timings.group(1):
        fail(f"accel TIMINGS missing {needle}")
profile_m = re.search(r"^BMLLM: PROFILE mode=infer .*?(\{.*\})$", accel_text, re.M)
if not profile_m:
    fail("accel: missing BMLLM: PROFILE JSON")
profile = json.loads(profile_m.group(1))
if profile.get("accel_backend") != "ounpu-cpu-adapter":
    fail(f"PROFILE accel_backend={profile.get('accel_backend')}")
if profile.get("accel_kernel") != "ounpu-cpu-kernels::gemm::matmul_f32_prepared":
    fail(f"PROFILE accel_kernel={profile.get('accel_kernel')}")
cpu_timings = re.search(r"^BMLLM: TIMINGS (.*)$", cpu_text, re.M)
if not cpu_timings:
    fail("cpu: missing BMLLM: TIMINGS")
if "accel_backend" in cpu_timings.group(1) or "accel_kernel" in cpu_timings.group(1):
    fail("default CPU TIMINGS unexpectedly contains accelerator provenance")
cpu_profile_m = re.search(r"^BMLLM: PROFILE mode=infer .*?(\{.*\})$", cpu_text, re.M)
if not cpu_profile_m:
    fail("cpu: missing BMLLM: PROFILE JSON")
cpu_profile = json.loads(cpu_profile_m.group(1))
if "accel_backend" in cpu_profile or "accel_kernel" in cpu_profile:
    fail("default CPU PROFILE unexpectedly contains accelerator provenance")
print("qemu-ounpu: PROFILE/TIMINGS provenance present on accel and absent on default CPU")

compare = kv_line(compare_text, "BMLLM: ACCEL_COMPARE", "compare")
if compare.get("tokens_match") != "1":
    fail(f"compare tokens did not match: {compare}")
if compare.get("matched") != "64" or compare.get("total") != "64":
    fail(f"compare matched={compare.get('matched')} total={compare.get('total')}")
if compare.get("steps_compared") != "64":
    fail(f"compare steps_compared={compare.get('steps_compared')}")
try:
    max_diff = float(compare["max_logit_abs_diff"])
except (KeyError, ValueError):
    fail(f"compare missing/invalid max_logit_abs_diff: {compare}")
if not math.isfinite(max_diff):
    fail(f"compare max_logit_abs_diff is not finite: {compare}")
print(
    "qemu-ounpu: compare tokens_match=1 matched=64/64 steps_compared=%s "
    "logits_compared=%s max_logit_abs_diff=%.9e non_bit_equal=%s/%s bit_identical=%s"
    % (
        compare["steps_compared"],
        compare["logits_compared"],
        max_diff,
        compare["non_bit_equal_logits"].split("/")[0],
        compare["logits_compared"],
        compare.get("bit_identical"),
    )
)
if compare.get("bit_identical") == "0":
    print("qemu-ounpu: note outputs are not bit-identical (expected for f32 tolerance contract)")
print(
    "qemu-ounpu: PASS (model=%s tokens=64/64 fallbacks=0 heap_baseline=ok "
    "decode_alloc_calls=0 max_logit_abs_diff=%.9e)"
    % (model_base, max_diff)
)
PY
then
    echo "qemu-ounpu: FAIL (logs: $cpu_log $accel_log $compare_log)" >&2
    for f in "$cpu_log" "$accel_log" "$compare_log"; do
        echo "--- $f" >&2
        grep -aE "BMLLM: (ACCEL|TOKENS|TIMINGS|PROFILE|INFER|PANIC|EXCEPTION)" "$f" | tail -20 >&2 || true
    done
    exit 1
fi
