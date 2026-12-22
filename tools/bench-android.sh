#!/usr/bin/env bash
# One-command Android benchmark driver: installs release APKs, prepares the
# model in app-private storage via the instrumentation APK, records read-only
# device properties, runs every matrix cell headless, and pulls schema-v2 benchmark
# JSON records into benchmarks/results/android/<date>/.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
exec python3 - "$ROOT" "$@" <<'PY'
import argparse
import base64
import datetime
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import uuid

ROOT = sys.argv[1]
sys.path.insert(0, os.path.join(ROOT, "tools"))
import device_guard  # noqa: E402
COMPONENT = "org.baremetal.llm.test/org.baremetal.llm.bench.BenchInstrumentation"
APP_ID = "org.baremetal.llm"
DEFAULT_APK = "apps/android/app/build/outputs/apk/release/app-release.apk"
DEFAULT_TEST_APK = "apps/android/app/build/outputs/apk/androidTest/release/app-release-androidTest.apk"


def die(msg):
    print(f"bench-android: error: {msg}", file=sys.stderr)
    sys.exit(2)


def log(msg=""):
    print(msg, flush=True)


def parse_args():
    p = argparse.ArgumentParser(
        prog="bench-android.sh",
        description="Run the Android headless benchmark matrix via instrumentation.",
    )
    p.add_argument("--serial", default=os.environ.get("ANDROID_SERIAL"),
                   help="adb device serial (or ANDROID_SERIAL)")
    p.add_argument("--model", required=True, help="host path to GGUF model")
    p.add_argument("--matrix", default="benchmarks/matrix.toml",
                   help="matrix TOML (default benchmarks/matrix.toml)")
    p.add_argument("--dry-run", action="store_true",
                   help="print planned cells without touching the device")
    p.add_argument("--cooldown-seconds", type=float, default=10.0,
                   help="cool-down wait between cells (default 10)")
    p.add_argument("--date", default=datetime.date.today().isoformat(),
                   help="results subdirectory date (default today local)")
    p.add_argument("--results-dir", default=None,
                   help="override results directory (default benchmarks/results/android/<date>)")
    p.add_argument("--apk", default=DEFAULT_APK, help="release app APK path")
    p.add_argument("--test-apk", default=DEFAULT_TEST_APK, help="release instrumentation APK path")
    p.add_argument("--backend", default="aarch64", choices=["aarch64", "scalar"],
                   help="backend name (default aarch64)")
    p.add_argument("--context-len", type=int, default=None,
                   help="override context_len (default model max_seq_len from device)")
    p.add_argument("--campaign", default=None,
                   help="campaign ID for every cell (default: a new ID for this invocation)")
    p.add_argument("--rebuild", action="store_true", help="force rebuild of release APKs")
    p.add_argument("--skip-build", action="store_true",
                   help="fail instead of building if an APK is missing")
    return p.parse_args(sys.argv[2:])


def strip_comment(line):
    in_str = False
    quote = ""
    for i, ch in enumerate(line):
        if in_str:
            if ch == quote:
                in_str = False
        elif ch in ('"', "'"):
            in_str = True
            quote = ch
        elif ch == "#":
            return line[:i]
    return line


def parse_value(raw):
    raw = raw.strip()
    if raw.startswith("[") and raw.endswith("]"):
        inner = raw[1:-1].strip()
        if not inner:
            return []
        return [parse_value(part) for part in inner.split(",") if part.strip() != ""]
    if raw.lower() in ("true", "false"):
        return raw.lower() == "true"
    if re.fullmatch(r"-?\d+", raw):
        return int(raw)
    if re.fullmatch(r"-?\d+\.\d+([eE][-+]?\d+)?", raw):
        return float(raw)
    if len(raw) >= 2 and raw[0] in ('"', "'") and raw[-1] == raw[0]:
        return raw[1:-1]
    raise ValueError(f"cannot parse TOML value: {raw}")


def parse_matrix(path):
    values = {}
    section = ""
    with open(path, "r", encoding="utf-8") as fh:
        for lineno, line in enumerate(fh, 1):
            text = strip_comment(line).strip()
            if not text:
                continue
            if text.startswith("[") and text.endswith("]"):
                section = text[1:-1].strip()
                continue
            if "=" not in text:
                raise ValueError(f"{path}:{lineno}: expected key = value")
            key, raw = text.split("=", 1)
            name = f"{section}.{key.strip()}" if section else key.strip()
            values[name] = parse_value(raw)

    def need(name):
        if name not in values:
            die(f"matrix {path} is missing {name}")
        return values[name]

    matrix = {
        "workers": need("matrix.workers"),
        "prompt_tokens": need("matrix.prompt_tokens"),
        "output_tokens": need("matrix.output_tokens"),
        "measured_runs": need("requirements.measured_runs_min"),
        "warmup_runs": need("requirements.warmup_runs_min"),
        "stop_at_eos": need("requirements.stop_at_eos"),
        "ui_enabled": values.get("requirements.ui_enabled", False),
        "temperature": need("requirements.sampler.temperature"),
        "top_k": need("requirements.sampler.top_k"),
        "top_p": need("requirements.sampler.top_p"),
        "seed": need("requirements.sampler.seed"),
    }
    for key in ("workers", "prompt_tokens", "output_tokens"):
        if not isinstance(matrix[key], list) or not matrix[key]:
            die(f"matrix {key} must be a non-empty array")
        matrix[key] = [int(v) for v in matrix[key]]
        if any(v <= 0 for v in matrix[key]):
            die(f"matrix {key} values must be positive")
    matrix["measured_runs"] = int(matrix["measured_runs"])
    matrix["warmup_runs"] = int(matrix["warmup_runs"])
    if matrix["measured_runs"] < 1:
        die("matrix requirements.measured_runs_min must be >= 1")
    if matrix["warmup_runs"] < 0:
        die("matrix requirements.warmup_runs_min must be >= 0")
    if matrix["ui_enabled"] is not False:
        die("matrix requirements.ui_enabled must be false (benchmarks are headless)")
    matrix["stop_at_eos"] = bool(matrix["stop_at_eos"])
    matrix["temperature"] = float(matrix["temperature"])
    matrix["top_k"] = int(matrix["top_k"])
    matrix["top_p"] = float(matrix["top_p"])
    matrix["seed"] = int(matrix["seed"])
    return matrix


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def safe_name(name):
    base = os.path.basename(name)
    base = re.sub(r"[^A-Za-z0-9._-]", "_", base)
    if not base or base in (".", ".."):
        return "model.gguf"
    return base


def resolve(root, path):
    return path if os.path.isabs(path) else os.path.join(root, path)


def adb_base(serial):
    return ["adb", "-s", serial]


def run(cmd, check=True, capture=True):
    proc = subprocess.run(
        cmd,
        stdout=subprocess.PIPE if capture else None,
        stderr=subprocess.STDOUT if capture else None,
        text=True,
    )
    out = proc.stdout or ""
    if check and proc.returncode != 0:
        raise RuntimeError(f"command failed ({proc.returncode}): {' '.join(cmd)}\n{out}")
    return proc.returncode, out


def adb_shell(serial, command):
    rc, out = run(adb_base(serial) + ["shell", command], check=False)
    return rc, out.strip()


def adb_shell_ok(serial, command):
    rc, out = adb_shell(serial, command)
    if rc != 0:
        raise RuntimeError(f"adb shell failed: {command}\n{out}")
    return out


def instrument(serial, config):
    b64 = base64.b64encode(
        json.dumps(config, separators=(",", ":")).encode("utf-8")
    ).decode("ascii")
    cmd = adb_base(serial) + [
        "shell", "am", "instrument", "-w", "-e", "config_b64", b64, COMPONENT
    ]
    rc, out = run(cmd, check=False)
    results = {}
    for line in out.splitlines():
        if line.startswith("INSTRUMENTATION_RESULT: "):
            rest = line[len("INSTRUMENTATION_RESULT: "):]
            if "=" in rest:
                key, value = rest.split("=", 1)
                results[key.strip()] = value
        elif line.startswith("INSTRUMENTATION_RESULT:"):
            rest = line[len("INSTRUMENTATION_RESULT:"):].strip()
            if "=" in rest:
                key, value = rest.split("=", 1)
                results[key.strip()] = value
    ok = results.get("ok") == "true"
    if not ok:
        detail = results.get("error", "instrumentation failed")
        error_class = results.get("error_class")
        if error_class:
            detail = f"{error_class}: {detail}"
        raise RuntimeError(f"instrumentation error: {detail}\n{out}")
    return results


def parse_kv_lines(text, delimiter="|"):
    rows = []
    for line in text.splitlines():
        line = line.strip()
        if not line:
            continue
        rows.append(line.split(delimiter))
    return rows


def to_int_or_none(value):
    value = value.strip()
    if re.fullmatch(r"-?\d+", value):
        return int(value)
    return None


def parse_battery(dumpsys):
    out = {}
    for key, name in (("level", "level_percent"), ("status", "status"),
                      ("temperature", "temperature_tenths_c")):
        m = re.search(rf"^\s*{key}:\s*(-?\d+)\s*$", dumpsys, re.MULTILINE)
        out[name] = int(m.group(1)) if m else None
    return out


def collect_device_snapshot(serial):
    snap = {
        "captured_at_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
    }
    props = {}
    prop_names = [
        "ro.product.manufacturer", "ro.product.model", "ro.product.device",
        "ro.product.board", "ro.product.name", "ro.hardware", "ro.boot.hardware",
        "ro.board.platform", "ro.build.fingerprint", "ro.build.display.id",
        "ro.build.id", "ro.build.type", "ro.build.tags",
        "ro.build.version.release", "ro.build.version.sdk",
    ]
    for name in prop_names:
        _, value = adb_shell(serial, f"getprop {name}")
        props[name] = value if value else None
    snap["props"] = props

    _, uname_r = adb_shell(serial, "uname -r")
    _, proc_version = adb_shell(serial, "cat /proc/version 2>/dev/null")
    snap["kernel"] = {
        "uname_r": uname_r if uname_r else None,
        "proc_version": proc_version if proc_version else None,
    }

    cpufreq_cmd = (
        'for d in /sys/devices/system/cpu/cpufreq/policy*; do '
        '[ -d "$d" ] || continue; n=${d##*/}; '
        'gov=$(cat "$d/scaling_governor" 2>/dev/null); '
        'cur=$(cat "$d/scaling_cur_freq" 2>/dev/null); '
        'if [ -z "$cur" ]; then cur=$(cat "$d/cpuinfo_cur_freq" 2>/dev/null); fi; '
        'max=$(cat "$d/scaling_max_freq" 2>/dev/null); '
        'min=$(cat "$d/scaling_min_freq" 2>/dev/null); '
        'cpus=$(cat "$d/related_cpus" 2>/dev/null | tr -s " " ","); '
        'hwmax=$(cat "$d/cpuinfo_max_freq" 2>/dev/null); '
        'echo "$n|$gov|$cur|$max|$min|$cpus|$hwmax"; done'
    )
    _, cpufreq_out = adb_shell(serial, cpufreq_cmd)
    policies = []
    for row in parse_kv_lines(cpufreq_out):
        row = row + [""] * (7 - len(row))
        policies.append({
            "policy": row[0] or None,
            "governor": row[1] or None,
            "cur_khz": to_int_or_none(row[2]),
            "max_khz": to_int_or_none(row[3]),
            "min_khz": to_int_or_none(row[4]),
            "related_cpus": [c for c in row[5].split(",") if c] if row[5] else [],
            "cpuinfo_max_khz": to_int_or_none(row[6]),
        })
    snap["cpufreq_policies"] = policies

    thermal_cmd = (
        'for z in /sys/class/thermal/thermal_zone*; do '
        '[ -d "$z" ] || continue; n=${z##*/}; '
        'type=$(cat "$z/type" 2>/dev/null); '
        'temp=$(cat "$z/temp" 2>/dev/null); '
        'echo "$n|$type|$temp"; done'
    )
    _, thermal_out = adb_shell(serial, thermal_cmd)
    zones = []
    for row in parse_kv_lines(thermal_out):
        row = row + [""] * (3 - len(row))
        zones.append({
            "zone": row[0] or None,
            "type": row[1] or None,
            "temp_mc": to_int_or_none(row[2]),
        })
    snap["thermal_zones"] = zones

    _, battery = adb_shell(serial, "dumpsys battery")
    snap["battery"] = parse_battery(battery)
    _, loadavg = adb_shell(serial, "cat /proc/loadavg 2>/dev/null")
    snap["loadavg"] = loadavg if loadavg else None
    _, power = adb_shell(serial, "dumpsys power")
    wake_match = re.search(r"mWakefulness=([A-Za-z]+)", power)
    snap["wakefulness"] = wake_match.group(1) if wake_match else None
    _, stay_on = adb_shell(serial, "settings get global stay_on_while_plugged_in 2>/dev/null")
    snap["stay_on_while_plugged_in"] = stay_on if stay_on and stay_on != "null" else None
    _, brightness = adb_shell(serial, "settings get system screen_brightness 2>/dev/null")
    snap["screen_brightness"] = brightness if brightness and brightness != "null" else None
    return snap


def is_emulator_snapshot(snapshot):
    props = snapshot.get("props", {})
    text = " ".join(
        str(props.get(k) or "") for k in (
            "ro.product.device", "ro.product.model", "ro.product.name",
            "ro.hardware", "ro.boot.hardware", "ro.build.fingerprint",
        )
    ).lower()
    return any(token in text for token in (
        "emulator", "sdk_gphone", "goldfish", "ranchu", "generic"
    ))


def measured(value):
    return {"status": "measured", "value": value}


def unavailable(reason):
    return {"status": "unavailable", "reason": reason}


def enrich_provenance(record, campaign_id, apk_sha, snapshot, requested_backend=None):
    """Fill schema-v2 provenance facts known only to the host harness."""
    prov = record.get("provenance")
    if not isinstance(prov, dict):
        return
    prov["campaign_id"] = measured(campaign_id)
    if apk_sha:
        prov["binary_sha256"] = measured(apk_sha)
    else:
        prov["binary_sha256"] = unavailable("APK SHA-256 was not computed by bench-android.sh")
    prov["boot_image_sha256"] = unavailable(
        "Android hosted app: no kernel boot image is built or flashed by this harness"
    )
    cores = []
    for policy in snapshot.get("cpufreq_policies", []) if isinstance(snapshot, dict) else []:
        cluster = None
        pname = policy.get("policy") or ""
        m = re.search(r"(\d+)$", pname)
        if m:
            cluster = int(m.group(1))
        for cpu_text in policy.get("related_cpus", []):
            try:
                cpu = int(cpu_text)
            except (TypeError, ValueError):
                continue
            cores.append({
                "cpu": cpu,
                "mpidr": None,
                "cluster": cluster,
                "part": None,
                "max_khz": policy.get("cpuinfo_max_khz"),
            })
    if cores:
        cores.sort(key=lambda c: c["cpu"])
        prov["cpu_topology"] = measured(cores)
    else:
        prov["cpu_topology"] = unavailable(
            "device snapshot did not report cpufreq policy/related_cpus topology"
        )
    prov["worker_affinity"] = unavailable(
        "Android hosted benchmark threads are scheduled by the OS; no main-core/pool-mask affinity is set"
    )
    # Keep the top-level evidence and provenance classification consistent.
    ev = record.get("evidence")
    if isinstance(ev, str):
        prov["evidence_classification"] = measured(ev)
    if isinstance(snapshot, dict):
        prov["environment_class"] = measured(
            "android_emulator" if is_emulator_snapshot(snapshot)
            else "android_physical_userspace"
        )
    else:
        prov["environment_class"] = unavailable(
            "device snapshot was unavailable for the emulator heuristic"
        )
    model_sha = record.get("model_sha256")
    if isinstance(model_sha, str) and re.fullmatch(r"[0-9a-f]{64}", model_sha):
        prov["model_fingerprint"] = measured(model_sha)
    else:
        prov["model_fingerprint"] = unavailable(
            "record model_sha256 is not a 64-hex SHA-256"
        )
    prompt_sha = record.get("prompt_sha256")
    if isinstance(prompt_sha, str) and re.fullmatch(r"[0-9a-f]{64}", prompt_sha):
        prov["prompt_token_ids"] = measured(prompt_sha)
    else:
        prov["prompt_token_ids"] = unavailable(
            "record prompt_sha256 is not a 64-hex SHA-256"
        )
    cfg = record.get("config") if isinstance(record.get("config"), dict) else {}
    ctx = cfg.get("context_len")
    prov["context_len"] = measured(ctx) if isinstance(ctx, int) and ctx >= 1 else unavailable(
        "record config.context_len is unavailable"
    )
    workers = cfg.get("workers")
    prov["workers"] = measured(workers) if isinstance(workers, int) and workers >= 1 else unavailable(
        "record config.workers is unavailable"
    )
    backend = record.get("backend")
    if isinstance(backend, str) and backend:
        prov["backend"] = measured(backend)
        if requested_backend in ("aarch64", "scalar"):
            prov["backend_fallback"] = measured(
                requested_backend == "aarch64" and backend == "aarch64-scalar"
            )
        else:
            prov["backend_fallback"] = unavailable(
                "requested backend was not recorded by bench-android.sh"
            )
    else:
        prov["backend"] = unavailable("record backend is unavailable")
        prov["backend_fallback"] = unavailable("record backend is unavailable")
    prov["cpu_affinity"] = unavailable(
        "Android hosted benchmark threads are scheduled by the OS; this path sets no CPU affinity"
    )
    prov["thermal_sensor"] = measured(
        "android:battery-temp (BatteryManager EXTRA_TEMPERATURE via NativeBridge.ThermalProvider)"
    )
    prov["thermal_boundary"] = measured(
        "battery temperature sampled by the JNI ThermalProvider at repetition start, each bounded prefill/decode step boundary before timed work, and repetition end"
    )
    if "weight_layout" not in prov:
        prov["weight_layout"] = unavailable(
            "weight layout was not reported by the Android producer"
        )


def build_apks(args):
    apk = resolve(ROOT, args.apk)
    test_apk = resolve(ROOT, args.test_apk)
    missing = not (os.path.isfile(apk) and os.path.isfile(test_apk))
    if args.rebuild or missing:
        if args.skip_build:
            die(f"missing APK(s): {apk} / {test_apk} (with --skip-build)")
        log("[build] running apps/android/build-release.sh")
        rc, out = run(["bash", os.path.join(ROOT, "apps/android/build-release.sh")], check=False)
        if rc != 0:
            die(f"release build failed:\n{out}")
        log(out.strip().splitlines()[-1] if out.strip() else "[build] done")
    if not os.path.isfile(apk):
        die(f"release app APK not found: {apk}")
    if not os.path.isfile(test_apk):
        die(f"release instrumentation APK not found: {test_apk}")
    return apk, test_apk


def main():
    args = parse_args()
    try:
        args.serial = device_guard.resolve_serial(args.serial, "bench-android")
    except device_guard.DeviceError as exc:
        die(str(exc))
    model_host = resolve(ROOT, args.model)
    matrix_path = resolve(ROOT, args.matrix)
    if not os.path.isfile(model_host):
        die(f"model not found: {model_host}")
    if not os.path.isfile(matrix_path):
        die(f"matrix not found: {matrix_path}")
    results_dir = (
        resolve(ROOT, args.results_dir)
        if args.results_dir
        else os.path.join(ROOT, "benchmarks", "results", "android", args.date)
    )
    matrix = parse_matrix(matrix_path)
    host_sha = sha256_file(model_host)
    host_size = os.path.getsize(model_host)
    model_name = safe_name(os.path.basename(model_host))
    model_stem = safe_name(os.path.splitext(model_name)[0])
    cells = [
        (p, g, w)
        for p in matrix["prompt_tokens"]
        for g in matrix["output_tokens"]
        for w in matrix["workers"]
    ]

    if args.dry_run:
        log(f"[dry-run] serial={args.serial}")
        log(f"[dry-run] model={model_host} ({host_size} bytes) sha256={host_sha}")
        log(f"[dry-run] matrix={matrix_path} reps={matrix['measured_runs']} warmup={matrix['warmup_runs']} "
            f"stop_at_eos={matrix['stop_at_eos']} ui_enabled=false sampler="
            f"temp={matrix['temperature']} top_k={matrix['top_k']} top_p={matrix['top_p']} seed={matrix['seed']}")
        log(f"[dry-run] apk={resolve(ROOT, args.apk)}")
        log(f"[dry-run] test_apk={resolve(ROOT, args.test_apk)}")
        log(f"[dry-run] backend={args.backend} cooldown_seconds={args.cooldown_seconds} results_dir={results_dir}")
        log(f"[dry-run] {len(cells)} matrix cell(s) planned (context_len defaults to model max_seq_len):")
        for idx, (p, g, w) in enumerate(cells, 1):
            name = f"android-{model_stem}-p{p}-g{g}-w{w}-c<ctx>-{args.backend}.json"
            log(f"[dry-run]   {idx:03d}: prompt_tokens={p} output_tokens={g} workers={w} -> {name}")
        return

    apk, test_apk = build_apks(args)
    log(f"[build] app APK: {apk} ({os.path.getsize(apk)} bytes)")
    log(f"[build] test APK: {test_apk} ({os.path.getsize(test_apk)} bytes)")

    rc, state = run(adb_base(args.serial) + ["get-state"], check=False)
    if rc != 0 or state.strip() != "device":
        die(f"adb device {args.serial!r} is not in 'device' state: {state.strip()}")
    try:
        device_guard.verify_android_device(args.serial, "bench-android")
    except device_guard.DeviceError as exc:
        die(str(exc))

    rc, out = run(adb_base(args.serial) + ["install", "-r", apk], check=False)
    if rc != 0 or "Success" not in out:
        die(f"failed to install app APK:\n{out}")
    log(f"[install] {os.path.basename(apk)} -> {args.serial}")
    rc, out = run(adb_base(args.serial) + ["install", "-r", test_apk], check=False)
    if rc != 0 or "Success" not in out:
        die(f"failed to install instrumentation APK:\n{out}")
    log(f"[install] {os.path.basename(test_apk)} -> {args.serial}")
    _, instr_list = adb_shell(args.serial, "pm list instrumentation")
    if COMPONENT not in instr_list:
        die(f"instrumentation {COMPONENT} not registered after install")
    if args.context_len is not None and args.context_len <= 0:
        die("--context-len must be >= 1")

    remote_tmp = f"/data/local/tmp/bmllm-bench-{model_name}"
    rc, out = run(adb_base(args.serial) + ["push", model_host, remote_tmp], check=False)
    if rc != 0:
        die(f"adb push failed:\n{out}")
    log(f"[push] {os.path.basename(model_host)} -> {remote_tmp}")
    adb_shell(args.serial, f"chmod 644 {remote_tmp} 2>/dev/null || true")
    _, remote_sha_out = adb_shell(args.serial, f"sha256sum {remote_tmp} 2>/dev/null")
    remote_sha = remote_sha_out.split()[0] if remote_sha_out.split() else ""
    if remote_sha != host_sha:
        die(f"on-device model SHA-256 mismatch: host {host_sha}, device {remote_sha or 'unavailable'}")
    log(f"[verify] on-device /data/local/tmp SHA-256 matches host: {host_sha}")

    prep = instrument(args.serial, {
        "op": "prepare",
        "model_name": model_name,
        "model_source": remote_tmp,
        "model_sha256": host_sha,
    })
    if prep.get("model_sha256") != host_sha:
        die(f"app-private model SHA-256 mismatch: expected {host_sha}, got {prep.get('model_sha256')}")
    if int(prep.get("model_bytes", "-1")) != host_size:
        die(f"app-private model size mismatch: expected {host_size}, got {prep.get('model_bytes')}")
    compare_tag = os.path.basename(results_dir.rstrip("/")) or args.date
    campaign_id = args.campaign or f"android-{uuid.uuid4()}"
    apk_sha = sha256_file(apk)
    model_path = prep["model_path"]
    model_info = json.loads(prep["model_info"])
    max_seq_len = int(model_info.get("config", {}).get("max_seq_len", 0))
    if max_seq_len <= 0:
        die(f"model info missing max_seq_len: {prep['model_info']}")
    log(f"[prepare] app-private model={model_path} sha256={host_sha} max_seq_len={max_seq_len}")

    os.makedirs(results_dir, exist_ok=True)
    meta_dir = os.path.join(results_dir, "meta")
    os.makedirs(meta_dir, exist_ok=True)
    meta_suffix = f"{model_stem}-{args.backend}"
    device_info_path = os.path.join(meta_dir, f"device-info-{meta_suffix}.json")
    manifest_path = os.path.join(meta_dir, f"manifest-{meta_suffix}.json")
    snapshot_start = collect_device_snapshot(args.serial)
    emulator = is_emulator_snapshot(snapshot_start)
    device_info = {
        "schema": "bmllm-android-device-info-v1",
        "adb_serial": args.serial,
        "device_class_heuristic": "emulator" if emulator else "physical",
        "model_file": model_name,
        "model_sha256": host_sha,
        "model_bytes": host_size,
        "matrix": os.path.relpath(matrix_path, ROOT),
        "backend": args.backend,
        "apk_sha256": apk_sha,
        "test_apk_sha256": sha256_file(test_apk),
        "campaign_id": campaign_id,
        "captured_at_start": snapshot_start,
        "captured_at_end": None,
        "notes": [
            "Device write scope: installs/replaces the release app + instrumentation APKs, pushes the model to /data/local/tmp and sets its mode 644, copies it into app-private filesDir/models, and writes cell JSON under app-private filesDir/results. Sysfs/property/battery/power reads are read-only; the script never runs adb root/su, changes device settings/governors, or touches partitions.",
            "thermal_zone temp_mc is the raw kernel millidegree-Celsius value when readable.",
            "Battery temperature comes from dumpsys battery (tenths C); per-run BatteryManager values are in each record.",
        ],
    }

    manifest = {
        "schema": "bmllm-android-run-manifest-v1",
        "started_at_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "finished_at_utc": None,
        "serial": args.serial,
        "model_path_host": model_host,
        "model_name": model_name,
        "model_sha256": host_sha,
        "model_path_device": model_path,
        "model_max_seq_len": max_seq_len,
        "matrix": os.path.relpath(matrix_path, ROOT),
        "cooldown_seconds": args.cooldown_seconds,
        "campaign_id": campaign_id,
        "context_len_override": args.context_len,
        "cells": [],
        "counts": {"ok": 0, "skipped": 0, "failed": 0},
    }

    context_len = args.context_len if args.context_len is not None else max_seq_len
    if context_len > max_seq_len:
        die(f"context_len {context_len} exceeds model max_seq_len {max_seq_len}")
    completed = 0
    try:
        for idx, (p, g, w) in enumerate(cells, 1):
            filename = f"android-{model_stem}-p{p}-g{g}-w{w}-c{context_len}-{args.backend}.json"
            cell = {
                "index": idx,
                "prompt_tokens": p,
                "output_tokens": g,
                "workers": w,
                "context_len": context_len,
                "backend": args.backend,
                "file": filename,
                "status": None,
            }
            if p + g > context_len:
                reason = (
                    f"prompt_tokens ({p}) + output_tokens ({g}) exceeds context_len ({context_len})"
                )
                log(f"[skip {idx}/{len(cells)}] p={p} g={g} w={w}: {reason}")
                cell["status"] = "skipped"
                cell["reason"] = reason
                manifest["cells"].append(cell)
                manifest["counts"]["skipped"] += 1
                continue
            if completed > 0 and args.cooldown_seconds > 0:
                log(f"[cooldown] waiting {args.cooldown_seconds:g}s before next cell")
                time.sleep(args.cooldown_seconds)
            log(f"[cell {idx}/{len(cells)}] p={p} g={g} w={w} ctx={context_len} backend={args.backend}")
            t0 = time.time()
            try:
                res = instrument(args.serial, {
                    "op": "bench",
                    "model": model_path,
                    "model_sha256": host_sha,
                    "prompt_tokens": p,
                    "output_tokens": g,
                    "context_len": context_len,
                    "workers": w,
                    "warmup_runs": matrix["warmup_runs"],
                    "measured_runs": matrix["measured_runs"],
                    "backend": args.backend,
                    "temperature": matrix["temperature"],
                    "top_k": matrix["top_k"],
                    "top_p": matrix["top_p"],
                    "seed": matrix["seed"],
                    "stop_at_eos": matrix["stop_at_eos"],
                    "output_file": filename,
                })
                record = json.loads(res["record_json"])
                if record.get("schema_version") != 2:
                    raise RuntimeError(f"record schema_version {record.get('schema_version')} != 2")
                if not isinstance(record.get("provenance"), dict):
                    raise RuntimeError("record missing schema-v2 provenance block")
                if record.get("model_sha256") != host_sha:
                    raise RuntimeError(
                        f"record model_sha256 {record.get('model_sha256')} != host {host_sha}"
                    )
                if record.get("failure") is not None:
                    raise RuntimeError(f"record failure: {record.get('failure')}")
                cfg = record.get("config", {})
                if len(cfg.get("prompt_tokens", [])) != p:
                    raise RuntimeError("record prompt_tokens length mismatch")
                if cfg.get("output_tokens") != g or cfg.get("context_len") != context_len:
                    raise RuntimeError("record output_tokens/context_len mismatch")
                if cfg.get("workers") != w:
                    raise RuntimeError("record workers mismatch")
                if cfg.get("warmup_runs") != matrix["warmup_runs"]:
                    raise RuntimeError("record warmup_runs mismatch")
                if cfg.get("measured_runs") != matrix["measured_runs"]:
                    raise RuntimeError("record measured_runs mismatch")
                if cfg.get("stop_at_eos") != matrix["stop_at_eos"]:
                    raise RuntimeError("record stop_at_eos mismatch")
                if cfg.get("ui_enabled") is not False:
                    raise RuntimeError("record ui_enabled must be false")
                if len(record.get("runs", [])) != matrix["measured_runs"]:
                    raise RuntimeError("record run count != measured_runs")
                evidence = record.get("evidence")
                if emulator:
                    if record.get("device") != "android-emulator" or evidence != "emulated":
                        raise RuntimeError(
                            f"emulator record mislabelled: device={record.get('device')} evidence={evidence}"
                        )
                else:
                    if evidence != "physical-device" or record.get("device") == "android-emulator":
                        raise RuntimeError(
                            f"physical record mislabelled: device={record.get('device')} evidence={evidence}"
                        )
                enrich_provenance(record, campaign_id, apk_sha, snapshot_start, args.backend)
                record_json = json.dumps(record, separators=(",", ":"), ensure_ascii=False)
                local_path = os.path.join(results_dir, filename)
                with open(local_path, "w", encoding="utf-8") as fh:
                    fh.write(record_json + "\n")
                cell["status"] = "ok"
                cell["record_json_file"] = filename
                cell["device_result_path"] = res.get("result_path")
                cell["wall_seconds"] = round(time.time() - t0, 3)
                cell["device"] = record.get("device")
                cell["evidence"] = evidence
                cell["backend_name"] = record.get("backend")
                log(f"[cell {idx}/{len(cells)}] ok ({cell['wall_seconds']:.2f}s) "
                    f"{record.get('device')} {evidence} {record.get('backend')} -> {local_path}")
                manifest["counts"]["ok"] += 1
                completed += 1
            except Exception as exc:
                cell["status"] = "failed"
                cell["error"] = str(exc)
                cell["wall_seconds"] = round(time.time() - t0, 3)
                manifest["counts"]["failed"] += 1
                log(f"[cell {idx}/{len(cells)}] FAILED: {exc}")
            manifest["cells"].append(cell)
    finally:
        try:
            device_info["captured_at_end"] = collect_device_snapshot(args.serial)
        except Exception as exc:
            device_info["captured_at_end"] = {"error": str(exc)}
        manifest["finished_at_utc"] = datetime.datetime.now(
            datetime.timezone.utc
        ).isoformat(timespec="seconds")
        with open(device_info_path, "w", encoding="utf-8") as fh:
            json.dump(device_info, fh, indent=2, sort_keys=True)
            fh.write("\n")
        with open(manifest_path, "w", encoding="utf-8") as fh:
            json.dump(manifest, fh, indent=2, sort_keys=True)
            fh.write("\n")

    log("")
    log(f"device class: {'emulator (emulated evidence)' if emulator else 'physical device'}")
    log(f"results: {results_dir}")
    log(f"counts: {manifest['counts']}")
    log(f"device-info: {device_info_path}")
    log(f"manifest: {manifest_path}")
    compare_tag = os.path.basename(results_dir.rstrip("/")) or args.date
    log(f"suggested compare: cargo run -p benchcmp -- --out benchmarks/results/compare-android-{compare_tag} "
        f"--title 'Android {compare_tag}' {results_dir}")
    if manifest["counts"]["failed"] > 0 or manifest["counts"]["ok"] == 0:
        sys.exit(1)


if __name__ == "__main__":
    try:
        main()
    except SystemExit:
        raise
    except Exception as exc:
        print(f"bench-android: error: {exc}", file=sys.stderr)
        sys.exit(2)
PY
