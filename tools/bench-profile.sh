#!/usr/bin/env bash
# Profiling overhead measurement (Phase 18F).
#
# Measures the profiler against itself with reversed run order between rounds
# to cancel ordering/thermal/load bias:
#   host:  compiled-out (--no-default-features) vs runtime-off vs runtime-on (HOST TESTED)
#   qemu:  EMULATED bmllm.mode=infer with bmllm.profile=0 vs bmllm.profile=1
#
# Usage:
#   tools/bench-profile.sh [--rounds N] [--host-model M] [--qemu-model M]
#                          [--json FILE] [--host-only] [--qemu-only]
# Defaults: rounds 4, host models/smollm2-135m-q4_0.gguf, qemu
# models/stories15M-q4_0.gguf, json benchmarks/results/phase18-profiling/overhead.json.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

rounds=4
host_model="models/smollm2-135m-q4_0.gguf"
qemu_model="models/stories15M-q4_0.gguf"
json_out="benchmarks/results/phase18-profiling/overhead.json"
do_host=1
do_qemu=1
while [ $# -gt 0 ]; do
  case "$1" in
    --rounds) rounds="$2"; shift ;;
    --host-model) host_model="$2"; shift ;;
    --qemu-model) qemu_model="$2"; shift ;;
    --json) json_out="$2"; shift ;;
    --host-only) do_qemu=0 ;;
    --qemu-only) do_host=0 ;;
    -h|--help) sed -n '2,14p' "$0"; exit 0 ;;
    *) echo "bench-profile: unknown option $1" >&2; exit 2 ;;
  esac
  shift
done

if [ ! -f "$host_model" ]; then tools/models/fetch.sh; fi
if [ ! -f "$qemu_model" ]; then tools/models/fetch.sh; fi

work="$root/target/bench-profile"
rm -rf "$work"
mkdir -p "$work"

if [ "$do_host" = 1 ]; then
  echo "[build] host profiler compiled out (--no-default-features)"
  cargo build --release -p telemetry --example profile_overhead --no-default-features >/dev/null
  cp target/release/examples/profile_overhead "$work/profile-overhead-compiled-out"
  echo "[build] host profiler compiled in"
  cargo build --release -p telemetry --example profile_overhead >/dev/null
  cp target/release/examples/profile_overhead "$work/profile-overhead-compiled-in"

  run_host() {
    local bin="$1" profile="$2" out="$3"
    "$bin" --model "$host_model" --profile "$profile" \
      --prompt-tokens 128 --gen 32 --ctx 2048 --workers 1 --reps 5 --warmup 1 \
      --json "$out" >/dev/null
  }
  echo "[host] $rounds rounds, order reversed between rounds"
  : > "$work/host-runs.jsonl"
  round=1
  while [ "$round" -le "$rounds" ]; do
    if [ $((round % 2)) -eq 1 ]; then
      order=("compiled-out:off" "compiled-in:off" "compiled-in:on")
    else
      order=("compiled-in:on" "compiled-in:off" "compiled-out:off")
    fi
    for item in "${order[@]}"; do
      kind="${item%%:*}"
      profile="${item##*:}"
      out="$work/host-${kind}-${profile}-r${round}.json"
      if [ "$kind" = "compiled-out" ]; then
        run_host "$work/profile-overhead-compiled-out" off "$out"
      else
        run_host "$work/profile-overhead-compiled-in" "$profile" "$out"
      fi
      python3 - "$out" "$round" "$kind" "$profile" >> "$work/host-runs.jsonl" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
print(json.dumps({
    "round": int(sys.argv[2]), "kind": sys.argv[3], "profile": sys.argv[4],
    "compiled_in": d["compiled_in"], "profile_requested": d["profile_requested"],
    "prefill_ns": d["prefill_ns"], "ttft_ns": d["ttft_ns"], "decode_ns": d["decode_ns"],
    "workers": d["workers"], "prompt_tokens": d["prompt_tokens"], "gen": d["gen"],
}, separators=(",", ":")))
PY
    done
    round=$((round + 1))
  done
fi

if [ "$do_qemu" = 1 ]; then
  if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "bench-profile: qemu-system-aarch64 not found" >&2
    exit 2
  fi
  img=$(BMLLM_MODEL_PATH="$qemu_model" kernel/mkimage.sh --features embed-model | tail -n 1)
  echo "[qemu] $rounds rounds, EMULATED (QEMU TCG), order reversed between rounds"
  : > "$work/qemu-runs.jsonl"
  round=1
  while [ "$round" -le "$rounds" ]; do
    if [ $((round % 2)) -eq 1 ]; then
      profiles=(0 1)
    else
      profiles=(1 0)
    fi
    for p in "${profiles[@]}"; do
      log="$work/qemu-profile${p}-r${round}.log"
      set +e
      python3 - "$log" 120 qemu-system-aarch64 -M virt,gic-version=3 -cpu cortex-a76 -smp 4 -m 2G \
        -nographic -kernel "$img" \
        -append "bmllm.mode=infer bmllm.thermal=allow-nosensor bmllm.profile=$p" <<'PY'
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
      set -e
      if [ "$rc" != 0 ]; then
        echo "bench-profile: qemu exit $rc (see $log)" >&2
        tail -5 "$log" >&2 || true
        exit 1
      fi
      python3 - "$log" "$round" "$p" >> "$work/qemu-runs.jsonl" <<'PY'
import json, re, sys
text = open(sys.argv[1], encoding="utf-8", errors="replace").read()
m = re.search(r"^BMLLM: TIMINGS .*?prefill_ns=(\d+) decode_ns=(\d+) decode_steps=(\d+)", text, re.M)
if not m:
    raise SystemExit(f"missing TIMINGS in {sys.argv[1]}")
profile = re.search(r"^BMLLM: PROFILE mode=infer .*?(\{.*\})$", text, re.M)
print(json.dumps({
    "round": int(sys.argv[2]), "profile": bool(int(sys.argv[3])),
    "prefill_ns": int(m.group(1)), "decode_ns": int(m.group(2)),
    "decode_steps": int(m.group(3)),
    "profile_line_present": profile is not None,
    "profile_enabled": json.loads(profile.group(1))["enabled"] if profile else None,
}, separators=(",", ":")))
PY
    done
    round=$((round + 1))
  done
fi

mkdir -p "$(dirname "$json_out")" "$work"
python3 - "$json_out" "$work" "$rounds" "$do_host" "$do_qemu" <<'PY'
import json, os, statistics, sys

out_path, work, rounds, do_host, do_qemu = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4] == "1", sys.argv[5] == "1"

def load_jsonl(name):
    p = os.path.join(work, name)
    if not os.path.exists(p):
        return []
    return [json.loads(l) for l in open(p) if l.strip()]

def med(xs):
    return statistics.median(xs) if xs else None

def agg(values):
    return {"n": len(values), "median": med(values), "min": min(values) if values else None,
            "max": max(values) if values else None}

result = {"evidence": "host-development" if do_host else "emulated",
          "rounds": rounds, "order_reversal": "alternating each round"}
if do_host:
    runs = load_jsonl("host-runs.jsonl")
    configs = {}
    for r in runs:
        key = r["kind"] if r["kind"] == "compiled-out" else r["profile"]
        c = configs.setdefault(key, {"prefill_ns": [], "ttft_ns": [], "decode_ns": []})
        for field in ("prefill_ns", "ttft_ns", "decode_ns"):
            c[field].extend(r[field])
    summary = {k: {f: agg(v[f]) for f in ("prefill_ns", "ttft_ns", "decode_ns")} for k, v in configs.items()}
    base = summary.get("off", {})
    for key, fields in summary.items():
        for f in ("prefill_ns", "decode_ns"):
            b, v = base.get(f, {}).get("median"), fields[f]["median"]
            fields[f]["overhead_pct_vs_runtime_off"] = (
                round((v - b) / b * 100.0, 3) if b and v is not None else None)
    result["host"] = {
        "evidence": "host-development",
        "device": "host",
        "model": "smollm2-135m-q4_0",
        "prompt_tokens": 128, "gen": 32, "context_len": 2048, "workers": 1,
        "reps_per_run": 5, "warmup_per_run": 1,
        "label": "HOST TESTED — development host only, never a hardware claim; single-threaded inline pool to keep the example feature-independent",
        "summary": summary,
        "runs": runs,
    }
if do_qemu:
    runs = load_jsonl("qemu-runs.jsonl")
    off = [r for r in runs if not r["profile"]]
    on = [r for r in runs if r["profile"]]
    summary = {}
    for name, rs in (("off", off), ("on", on)):
        summary[name] = {
            "prefill_ns": agg([r["prefill_ns"] for r in rs]),
            "decode_ns": agg([r["decode_ns"] for r in rs]),
            "profile_line_present": all(r["profile_line_present"] for r in rs) if rs else None,
        }
    if off and on:
        for f in ("prefill_ns", "decode_ns"):
            b, v = summary["off"][f]["median"], summary["on"][f]["median"]
            summary["on"][f]["overhead_pct_vs_off"] = (
                round((v - b) / b * 100.0, 3) if b and v is not None else None)
    result["qemu"] = {
        "evidence": "emulated",
        "device": "qemu-virt",
        "model": "stories15M-q4_0",
        "mode": "bmllm.mode=infer", "smp": 4,
        "label": "EMULATED (QEMU TCG) — functional/development evidence only, not a hardware measurement",
        "summary": summary,
        "runs": runs,
    }
os.makedirs(os.path.dirname(out_path) or ".", exist_ok=True)
with open(out_path, "w", encoding="utf-8") as fh:
    json.dump(result, fh, indent=2, sort_keys=True)
    fh.write("\n")
print(json.dumps(result.get("host", {}).get("summary", {}), indent=2, sort_keys=True))
print(json.dumps(result.get("qemu", {}).get("summary", {}), indent=2, sort_keys=True))
print(f"bench-profile: wrote {out_path}")
PY
