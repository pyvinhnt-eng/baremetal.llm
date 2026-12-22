#!/usr/bin/env bash
# Phase 18G benchmark harness: one workload config -> schema-v2 records from
# all runners. Thin runner scripts (tools/bench-*.sh) dispatch here.
#
# Runners:
#   host                     hosted bmllm (HostDevelopment; NOT hardware)
#   baremetal --target qemu  QEMU kernel bench (Emulated; NOT hardware)
#   baremetal --target alioth  physical bare-metal plan (PENDING device window)
#   android-llamacpp         Android llama.cpp CPU via device adapter (PENDING)
#   android-ounpu --mode cpu|accelerated  OpenUnifiedNPU CPU/accelerated (PENDING)
# All runners validate the workload (model sha256, quantization, exact prompt
# token ids, context, gen, threads, repetitions) and write schema-v2 JSON with
# the additive `workload` descriptor. Android runners never write to the
# device: they run read-only adb shell commands against files the owner already
# provisioned under /data/local/tmp.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
exec python3 - "$ROOT" "$@" <<'PYHARNESS'
import datetime
import hashlib
import json
import os
import re
import shlex
import shutil
import struct
import subprocess
import sys

ROOT = sys.argv[1]
ARGV = sys.argv[2:]
sys.path.insert(0, os.path.join(ROOT, "tools"))
import device_guard  # noqa: E402


def die(msg):
    print(f"bench-harness: error: {msg}", file=sys.stderr)
    sys.exit(2)


def log(msg=""):
    print(msg, flush=True)


def resolve(path):
    return path if os.path.isabs(path) else os.path.join(ROOT, path)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def prompt_sha256(tokens):
    h = hashlib.sha256()
    for t in tokens:
        h.update(struct.pack("<I", t))
    return h.hexdigest()


def strip_comment(line):
    quote = None
    for i, ch in enumerate(line):
        if quote:
            if ch == quote:
                quote = None
        elif ch in ('"', "'"):
            quote = ch
        elif ch == "#":
            return line[:i]
    return line


def split_top(text):
    parts, cur, quote, depth = [], [], None, 0
    for ch in text:
        if quote:
            cur.append(ch)
            if ch == quote:
                quote = None
        elif ch in ('"', "'"):
            quote = ch
            cur.append(ch)
        elif ch in "[{":
            depth += 1
            cur.append(ch)
        elif ch in "]}":
            depth -= 1
            cur.append(ch)
        elif ch == "," and depth == 0:
            parts.append("".join(cur))
            cur = []
        else:
            cur.append(ch)
    if cur and "".join(cur).strip():
        parts.append("".join(cur))
    return parts


def parse_value(raw):
    raw = raw.strip()
    if raw.startswith("[") and raw.endswith("]"):
        inner = raw[1:-1].strip()
        if not inner:
            return []
        return [parse_value(p) for p in split_top(inner) if p.strip()]
    if raw.lower() in ("true", "false"):
        return raw.lower() == "true"
    if re.fullmatch(r"-?\d+", raw):
        return int(raw)
    if re.fullmatch(r"-?\d+\.\d+([eE][-+]?\d+)?", raw):
        return float(raw)
    if len(raw) >= 2 and raw[0] in ('"', "'") and raw[-1] == raw[0]:
        return raw[1:-1]
    raise ValueError(f"cannot parse TOML value: {raw}")


def parse_toml(path):
    root = {}
    section = root
    with open(path, "r", encoding="utf-8") as fh:
        for lineno, line in enumerate(fh, 1):
            text = strip_comment(line).strip()
            if not text:
                continue
            if text.startswith("[") and text.endswith("]"):
                names = [n.strip() for n in text[1:-1].split(".")]
                section = root
                for name in names:
                    section = section.setdefault(name, {})
                continue
            if "=" not in text:
                raise ValueError(f"{path}:{lineno}: expected key = value")
            key, raw = text.split("=", 1)
            section[key.strip()] = parse_value(raw)
    return root


class Opts:
    def __init__(self):
        self.workload = "benchmarks/workloads/smollm2-135m-q4_0.toml"
        self.out = None
        self.dry_run = False
        self.variant = "cpu"
        self.target = "qemu"
        self.serial = os.environ.get("ANDROID_SERIAL")
        self.device_bin = None
        self.device_model = None
        self.mode = "cpu"
        self.campaign = None
        self.cooldown = 10.0
        self.serial_log = None
        self.boot_image = None
        self.force = False


def parse_opts(argv):
    o = Opts()
    i = 0
    while i < len(argv):
        a = argv[i]
        def take():
            nonlocal i
            i += 1
            if i >= len(argv):
                die(f"missing value for {a}")
            return argv[i]
        if a == "--workload":
            o.workload = take()
        elif a == "--out":
            o.out = take()
        elif a == "--dry-run":
            o.dry_run = True
        elif a == "--force":
            o.force = True
        elif a == "--variant":
            o.variant = take()
            if o.variant not in ("cpu", "optimized", "scalar"):
                die(f"unknown --variant {o.variant} (use cpu|optimized|scalar)")
        elif a == "--target":
            o.target = take()
            if o.target not in ("qemu", "alioth"):
                die(f"unknown --target {o.target} (use qemu|alioth)")
        elif a == "--serial":
            o.serial = take()
        elif a == "--device-bin":
            o.device_bin = take()
        elif a == "--device-model":
            o.device_model = take()
        elif a == "--mode":
            o.mode = take()
            if o.mode not in ("cpu", "accelerated"):
                die("--mode must be cpu|accelerated")
        elif a == "--campaign":
            o.campaign = take()
        elif a == "--cooldown-seconds":
            o.cooldown = float(take())
        elif a == "--serial-log":
            o.serial_log = take()
        elif a == "--boot-image":
            o.boot_image = take()
        elif a in ("-h", "--help"):
            print(__doc__)
            sys.exit(0)
        else:
            die(f"unknown option: {a}")
        i += 1
    return o


def load_workload(path, require_model):
    p = resolve(path)
    if not os.path.isfile(p):
        die(f"workload not found: {p}")
    cfg = parse_toml(p)
    try:
        model = cfg["model"]
        w = cfg["workload"]
        sampler = cfg["sampler"]
        pre = cfg.get("preconditions", {})
        name = cfg["name"]
    except KeyError as exc:
        die(f"workload {p} missing key {exc}")
    if cfg.get("schema_version") != 1:
        die("workload schema_version must be 1")
    tokens = w.get("prompt_tokens")
    if not isinstance(tokens, list) or not tokens or not all(isinstance(t, int) and 0 <= t < 2**32 for t in tokens):
        die("workload.prompt_tokens must be a non-empty array of u32 token ids")
    for key in ("context_len", "output_tokens", "workers", "warmup_runs", "measured_runs"):
        if not isinstance(w.get(key), int):
            die(f"workload.{key} must be an integer")
    if w["output_tokens"] < 1 or w["workers"] < 1 or w["measured_runs"] < 1 or w["warmup_runs"] < 0:
        die("workload gen/threads/repetitions out of range")
    if len(tokens) + w["output_tokens"] > w["context_len"]:
        die("workload context_len must be >= prompt_tokens + output_tokens")
    if w.get("load_mode") not in ("cold", "warm"):
        die("workload.load_mode must be cold or warm")
    if w.get("ui_enabled") is not False:
        die("workload.ui_enabled must be false")
    if w.get("stop_at_eos") not in (True, False):
        die("workload.stop_at_eos must be boolean")
    if not all(k in sampler for k in ("temperature", "top_k", "top_p", "seed")):
        die("workload [sampler] missing key")
    model_path = resolve(model["file"])
    if os.path.isfile(model_path):
        actual = sha256_file(model_path)
        if actual != model["sha256"]:
            die(f"model sha256 mismatch: {model_path} has {actual}, workload expects {model['sha256']}")
    elif require_model:
        die(f"model file not found: {model_path} (run tools/models/fetch.sh)")
    else:
        log(f"[dry-run] model file not present locally; using configured sha256 {model['sha256']}")
    wl = {
        "path": p,
        "name": name,
        "model_path": model_path,
        "model_file": model["file"],
        "model_sha256": model["sha256"],
        "quantization": model["quantization"],
        "architecture": model.get("architecture", "llama"),
        "prompt_tokens": tokens,
        "prompt_sha256": prompt_sha256(tokens),
        "context_len": w["context_len"],
        "output_tokens": w["output_tokens"],
        "workers": w["workers"],
        "affinity": w.get("affinity", "platform-default"),
        "load_mode": w["load_mode"],
        "warmup_runs": w["warmup_runs"],
        "measured_runs": w["measured_runs"],
        "stop_at_eos": w["stop_at_eos"],
        "ui_enabled": w["ui_enabled"],
        "sampler": {
            "temperature": float(sampler["temperature"]),
            "top_k": int(sampler["top_k"]),
            "top_p": float(sampler["top_p"]),
            "seed": int(sampler["seed"]),
        },
        "thermal_precondition": pre.get("thermal"),
        "battery_precondition": pre.get("battery"),
    }
    return wl


def default_out(runner, wl):
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    return os.path.join(ROOT, "benchmarks", "results", "phase18", f"{runner}-{wl['name']}-w{wl['workers']}-{stamp}.json")


def write_record(path, record, opts):
    validate_shape(record)
    full = resolve(path)
    if os.path.exists(full) and not opts.force:
        die(f"refusing to overwrite existing result {full} (pass a new --out)")
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w", encoding="utf-8") as fh:
        fh.write(json.dumps(record, separators=(",", ":"), ensure_ascii=False) + "\n")
    log(f"bench-harness: wrote {full} (schema v2, runner={record['workload']['runner']}, "
        f"evidence={record['evidence']}, runs={len(record['runs'])})")
    return full


def validate_shape(r):
    required = [
        "schema_version", "device", "hardware_variant", "boot_env", "firmware",
        "git_commit", "build_id", "compiler", "target_features", "cpu_features",
        "backend", "model_sha256", "model_arch", "quantization", "prompt_sha256",
        "config", "model_load_ns", "engine_init_ns", "weight_bytes",
        "kv_cache_bytes", "scratch_bytes", "peak_engine_alloc_bytes",
        "system_available_bytes", "runs", "energy_method", "energy_boundary",
        "energy_joules", "evidence", "failure", "provenance", "workload",
    ]
    missing = [k for k in required if k not in r]
    if missing:
        die(f"internal error: record missing schema fields {missing}")
    if r["schema_version"] != 2:
        die("internal error: runner record schema_version != 2")
    if not isinstance(r["provenance"], dict):
        die("internal error: runner record missing provenance")


def add_workload(record, wl, runner, variant, affinity=None):
    record["workload"] = {
        "name": wl["name"],
        "runner": runner,
        "variant": variant,
        "affinity": affinity if affinity is not None else wl["affinity"],
        "load_mode": wl["load_mode"],
        "thermal_precondition": wl["thermal_precondition"],
        "battery_precondition": wl["battery_precondition"],
    }
    return record


def check_record_matches_workload(r, wl):
    checks = [
        (r.get("model_sha256") == wl["model_sha256"], "model_sha256"),
        (r.get("quantization") == wl["quantization"], "quantization"),
        (r.get("prompt_sha256") == wl["prompt_sha256"], "prompt_sha256"),
    ]
    cfg = r.get("config", {})
    checks += [
        (cfg.get("prompt_tokens") == wl["prompt_tokens"], "config.prompt_tokens"),
        (cfg.get("context_len") == wl["context_len"], "config.context_len"),
        (cfg.get("output_tokens") == wl["output_tokens"], "config.output_tokens"),
        (cfg.get("workers") == wl["workers"], "config.workers"),
        (cfg.get("warmup_runs") == wl["warmup_runs"], "config.warmup_runs"),
        (cfg.get("measured_runs") == wl["measured_runs"], "config.measured_runs"),
        (cfg.get("stop_at_eos") == wl["stop_at_eos"], "config.stop_at_eos"),
        (cfg.get("ui_enabled") is False, "config.ui_enabled"),
        (cfg.get("sampler") == wl["sampler"], "config.sampler"),
    ]
    bad = [name for ok, name in checks if not ok]
    if bad:
        die("produced record does not match workload: " + ", ".join(bad))
    if len(r.get("runs", [])) != wl["measured_runs"]:
        die(f"record has {len(r.get('runs', []))} measured runs, workload expects {wl['measured_runs']}")


# ------------------------------------------------------------------ host

def cmd_host(opts):
    wl = load_workload(opts.workload, require_model=not opts.dry_run)
    binary = os.path.join(ROOT, "target", "release", "bmllm")
    if opts.variant == "scalar":
        backend = "scalar"
    elif opts.variant == "optimized":
        backend = "aarch64"
    else:
        backend = "aarch64" if os.uname().machine in ("arm64", "aarch64") else "scalar"
    out = opts.out or default_out("host-bmllm", wl)
    sampler = wl["sampler"]
    cmd = [
        binary, "bench",
        "--model", wl["model_path"],
        "--prompt-tokens", str(len(wl["prompt_tokens"])),
        "--gen", str(wl["output_tokens"]),
        "--ctx", str(wl["context_len"]),
        "--workers", str(wl["workers"]),
        "--reps", str(wl["measured_runs"]),
        "--warmup", str(wl["warmup_runs"]),
        "--backend", backend,
        "--temp", str(sampler["temperature"]),
        "--top-k", str(sampler["top_k"]),
        "--top-p", str(sampler["top_p"]),
        "--seed", str(sampler["seed"]),
    ]
    if wl["stop_at_eos"]:
        cmd.append("--stop-at-eos")
    # Interleaved Q4_0/Q8_0 weights, as the Android app and the kernel load
    # them by default. The record's provenance.weight_layout names the layout.
    if os.environ.get("BMLLM_BENCH_REPACK") == "1":
        cmd.append("--repack")
    tmp = os.path.join(ROOT, "target", "bench-harness", f"raw-host-{os.getpid()}.json")
    cmd += ["--json", tmp]
    if opts.dry_run:
        log("[dry-run] host runner commands:")
        log("  cargo build --release -p platform-hosted --bin bmllm")
        log("  " + shlex.join(cmd))
        log(f"[dry-run] output record: {out}")
        return
    if not os.path.isfile(binary):
        rc = subprocess.run(["cargo", "build", "--release", "-p", "platform-hosted", "--bin", "bmllm"], cwd=ROOT).returncode
        if rc != 0:
            die("failed to build platform-hosted bmllm")
    os.makedirs(os.path.dirname(tmp), exist_ok=True)
    env = dict(os.environ)
    if opts.campaign:
        env["BMLLM_CAMPAIGN_ID"] = opts.campaign
    if subprocess.run(cmd, cwd=ROOT, env=env).returncode != 0:
        die("bmllm bench failed")
    with open(tmp, "r", encoding="utf-8") as fh:
        record = json.load(fh)
    os.remove(tmp)
    check_record_matches_workload(record, wl)
    add_workload(record, wl, "host-bmllm", opts.variant)
    write_record(out, record, opts)


# -------------------------------------------------------------- baremetal

def cmd_baremetal(opts):
    wl = load_workload(opts.workload, require_model=not opts.dry_run)
    runner = "baremetal-llm-cpu" if opts.variant == "cpu" else "baremetal-llm-optimized"
    out = opts.out or default_out(runner, wl)
    extra_parts = []
    affinity = wl["affinity"]
    if opts.variant == "scalar":
        extra_parts.append("bmllm.backend=scalar")
    elif opts.variant == "optimized" and opts.target == "alioth":
        extra_parts += ["bmllm.main=7", "bmllm.pool=f0", "bmllm.cpufreq=max"]
        affinity = "alioth main=7 pool=f0 (Prime+Gold)"
    elif opts.variant == "optimized":
        extra_parts.append("bmllm.backend=aarch64")
        affinity = "qemu/tcg scheduler default (alioth affinity not applicable)"
    elif opts.variant == "cpu" and opts.target == "alioth":
        extra_parts.append("bmllm.smp=on")
        affinity = "alioth default pool (Prime+Gold)"
    if opts.target == "qemu":
        env_items = {
            "BMLLM_MODEL_PATH": wl["model_path"],
            "BMLLM_QEMU_SMP": str(wl["workers"]),
            "BMLLM_BENCH_PROMPT": str(len(wl["prompt_tokens"])),
            "BMLLM_BENCH_GEN": str(wl["output_tokens"]),
            "BMLLM_BENCH_CTX": str(wl["context_len"]),
            "BMLLM_BENCH_WARMUP": str(wl["warmup_runs"]),
            "BMLLM_BENCH_RUNS": str(wl["measured_runs"]),
            "BMLLM_BENCH_EXTRA_ARGS": " ".join(extra_parts),
            "BMLLM_QEMU_OUT_DIR": os.path.join(ROOT, "target", "bench-harness", "raw-qemu"),
            "BMLLM_QEMU_LOG": os.path.join(ROOT, "target", "bench-harness", "qemu-bench.log"),
            "BMLLM_QEMU_TIMEOUT": os.environ.get("BMLLM_QEMU_TIMEOUT", "900"),
        }
        prefix = " ".join(f"{k}={shlex.quote(v)}" for k, v in env_items.items())
        if opts.dry_run:
            log("[dry-run] baremetal QEMU runner (EMULATED) command:")
            log(f"  {prefix} tools/qemu-bench.sh")
            log(f"[dry-run] bootargs: bmllm.mode=bench bmllm.thermal=allow-nosensor "
                f"bmllm.bench.prompt={len(wl['prompt_tokens'])} bmllm.bench.gen={wl['output_tokens']} "
                f"bmllm.bench.ctx={wl['context_len']} bmllm.bench.warmup={wl['warmup_runs']} "
                f"bmllm.bench.runs={wl['measured_runs']} {' '.join(extra_parts)}".strip())
            log(f"[dry-run] output record: {out}")
            return
        env = dict(os.environ)
        env.update(env_items)
        proc = subprocess.run(["bash", os.path.join(ROOT, "tools", "qemu-bench.sh")],
                              cwd=ROOT, env=env, capture_output=True, text=True)
        if proc.returncode != 0:
            die(f"qemu-bench failed ({proc.returncode}):\n{proc.stdout}\n{proc.stderr}")
        lines = proc.stdout.splitlines()
        written = None
        for line in lines:
            if line.startswith("BMLLM: PROFILE ") or line.startswith("BMLLM: BENCH") or line.startswith("BMLLM: mode=bench"):
                log(line)
            if line.startswith("qemu-bench: wrote "):
                written = line.split(" ", 2)[2].split(" (", 1)[0]
        if not written or not os.path.isfile(written):
            die(f"could not find qemu-bench output record:\n{proc.stdout}\n{proc.stderr}")
        with open(written, "r", encoding="utf-8") as fh:
            record = json.load(fh)
        check_record_matches_workload(record, wl)
        add_workload(record, wl, runner, opts.variant, affinity=affinity)
        write_record(out, record, opts)
        return

    # Physical alioth: this harness does not touch the phone; dry-run prints
    # the exact RAM-only build/boot/extract sequence, and an owner-provided
    # serial log can be processed with --serial-log/--boot-image.
    bootargs = [
        "bmllm.stage=2", "bmllm.mode=bench", "bmllm.usb=acm", "bmllm.smmu=usb-bypass",
        "bmllm.failsafe=reset", "bmllm.wdt=on", "bmllm.deadline=600",
        f"bmllm.bench.prompt={len(wl['prompt_tokens'])}",
        f"bmllm.bench.gen={wl['output_tokens']}",
        f"bmllm.bench.ctx={wl['context_len']}",
        f"bmllm.bench.warmup={wl['warmup_runs']}",
        f"bmllm.bench.runs={wl['measured_runs']}",
    ] + extra_parts
    cmdline = " ".join(bootargs)
    image = os.path.join(ROOT, "target", "alioth", f"bench-{wl['name']}-{opts.variant}.img")
    img_out = os.path.join(ROOT, "target", "alioth", f"bench-{wl['name']}-{opts.variant}.boot.img")
    serial_log = opts.serial_log or os.path.join(ROOT, "target", "alioth", f"bench-{wl['name']}-{opts.variant}.log")
    commands = [
        f"BMLLM_MODEL_PATH={shlex.quote(wl['model_path'])} kernel/mkimage.sh --features alioth-smp",
        f"tools/alioth-bootimg.sh --dtb target/alioth/alioth.dtb --image <mkimage output> --out {shlex.quote(img_out)} --cmdline {shlex.quote(cmdline)}",
        f"tools/alioth-run.sh {shlex.quote(img_out)} --log {shlex.quote(serial_log)}",
        f"python3 tools/qemu-extract-results.py --boot-image {shlex.quote(img_out)} --out-dir <raw-dir> {shlex.quote(serial_log)}",
    ]
    if opts.dry_run:
        log("[dry-run] physical alioth bare-metal runner (PENDING device window; no phone access):")
        log(f"  # workload={wl['name']} runner={runner} variant={opts.variant} workers={wl['workers']}")
        for c in commands:
            log("  " + c)
        log(f"[dry-run] then re-run with --serial-log {serial_log} --boot-image {img_out} --out {out}")
        return
    if not (opts.serial_log and opts.boot_image):
        die("physical alioth runs require --serial-log LOG --boot-image IMG captured by the owner; "
            "use --dry-run to print the exact RAM-only commands (PENDING device window)")
    raw_dir = os.path.join(ROOT, "target", "bench-harness", "raw-alioth")
    os.makedirs(raw_dir, exist_ok=True)
    proc = subprocess.run(
        ["python3", os.path.join(ROOT, "tools", "qemu-extract-results.py"),
         "--boot-image", resolve(opts.boot_image), "--out-dir", raw_dir, resolve(opts.serial_log)],
        cwd=ROOT, capture_output=True, text=True,
    )
    if proc.returncode != 0:
        die(f"result extraction failed:\n{proc.stdout}\n{proc.stderr}")
    candidates = sorted(
        (os.path.join(raw_dir, f) for f in os.listdir(raw_dir) if f.endswith(".json")),
        key=os.path.getmtime,
    )
    if not candidates:
        die("no JSON result frame found in serial log")
    with open(candidates[-1], "r", encoding="utf-8") as fh:
        record = json.load(fh)
    check_record_matches_workload(record, wl)
    add_workload(record, wl, runner, opts.variant, affinity=affinity)
    write_record(out, record, opts)


# --------------------------------------------------------------- Android

def adb_base(serial):
    return ["adb", "-s", serial]


def adb_shell_cmd(serial, command):
    return adb_base(serial) + ["shell", command]


def measured(v):
    return {"status": "measured", "value": v}


def unavailable(reason):
    return {"status": "unavailable", "reason": reason}


def git_revision():
    try:
        out = subprocess.check_output(["git", "-C", ROOT, "rev-parse", "HEAD"], text=True).strip()
        return measured(out) if out else unavailable("git HEAD unavailable")
    except Exception:
        return unavailable("git HEAD unavailable")


def base_provenance(
    evidence, model_sha, prompt_sha, campaign, binary_sha, cores=None,
    environment_class=None, context_len=None, workers=None, backend=None,
    backend_fallback=None, weight_layout=None, cpu_affinity=None,
    thermal_sensor=None, thermal_boundary=None,
):
    cores_field = measured(cores) if cores else unavailable(
        "device snapshot did not report cpufreq policy/related_cpus topology"
    )
    hex64 = re.compile(r"[0-9a-f]{64}")
    env_class = environment_class if environment_class in (
        "host_development", "android_emulator", "android_physical_userspace",
        "qemu_bare_metal", "physical_bare_metal",
    ) else None
    return {
        "git_revision": unavailable("external Android engine; source revision not captured by this harness"),
        "source_tree_hash": unavailable("external Android engine; source tree not captured"),
        "source_tree_dirty": unavailable("external Android engine; source tree not captured"),
        "build_profile": unavailable("external Android engine; build profile not captured"),
        "build_features": unavailable("external Android engine; build features not captured"),
        "build_target": unavailable("external Android engine; built outside this repository"),
        "rustc_version": unavailable("external Android engine; compiler not captured"),
        "model_sha256": measured(model_sha),
        "prompt_sha256": measured(prompt_sha),
        "binary_sha256": measured(binary_sha) if binary_sha else unavailable("device adapter SHA-256 unavailable"),
        "boot_image_sha256": unavailable("Android hosted app: no kernel boot image is flashed by this harness"),
        "campaign_id": measured(campaign),
        "cpu_topology": cores_field,
        "worker_affinity": unavailable("Android hosted benchmark threads are scheduled by the OS; no affinity is set"),
        "frequency_observations": unavailable("external adapter did not report CPU frequency samples"),
        "thermal_observations": unavailable("external adapter did not report thermal samples"),
        "evidence_classification": measured(evidence),
        "environment_class": measured(env_class) if env_class else unavailable(
            "environment class could not be determined for the device snapshot"
        ),
        "model_fingerprint": measured(model_sha) if isinstance(model_sha, str) and hex64.fullmatch(model_sha)
        else unavailable("workload model SHA-256 is not a 64-hex fingerprint"),
        "prompt_token_ids": measured(prompt_sha) if isinstance(prompt_sha, str) and hex64.fullmatch(prompt_sha)
        else unavailable("workload prompt digest is not a 64-hex SHA-256"),
        "context_len": measured(context_len) if isinstance(context_len, int) and context_len >= 1
        else unavailable("workload context_len is unavailable"),
        "workers": measured(workers) if isinstance(workers, int) and workers >= 1
        else unavailable("workload workers is unavailable"),
        "backend": measured(backend) if isinstance(backend, str) and backend
        else unavailable("record backend is unavailable"),
        "backend_fallback": measured(backend_fallback) if isinstance(backend_fallback, bool)
        else unavailable("external adapter did not report whether the backend fell back"),
        "weight_layout": measured(weight_layout) if isinstance(weight_layout, str) and weight_layout
        else unavailable("external adapter did not report the loaded weight layout; it is not inferred from quantization"),
        "cpu_affinity": measured(cpu_affinity) if isinstance(cpu_affinity, str) and cpu_affinity
        else unavailable("Android hosted benchmark threads are scheduled by the OS; no affinity is set"),
        "thermal_sensor": measured(thermal_sensor) if isinstance(thermal_sensor, str) and thermal_sensor
        else unavailable("external adapter did not report a thermal sensor identity"),
        "thermal_boundary": measured(thermal_boundary) if isinstance(thermal_boundary, str) and thermal_boundary
        else unavailable("external adapter did not report a thermal sampling boundary"),
    }


def parse_snapshot_outputs(snapshot):
    props = snapshot.get("props", {})
    return {
        "device": props.get("ro.product.model") or props.get("ro.product.device") or "android-device",
        "hardware_variant": props.get("ro.product.board") or props.get("ro.product.device"),
        "emulator": any(
            tok in " ".join(str(v or "") for v in props.values()).lower()
            for tok in ("emulator", "sdk_gphone", "goldfish", "ranchu", "generic")
        ),
        "battery": snapshot.get("battery"),
    }


def android_snapshot_plan(serial, device_model):
    """Read-only adb shell commands used for device facts (never writes)."""
    shell_cmds = [
        "sha256sum " + shlex.quote(device_model),
        "getprop ro.product.model",
        "getprop ro.product.device",
        "getprop ro.product.board",
        "getprop ro.board.platform",
        "getprop ro.build.fingerprint",
        "getprop ro.build.version.release",
        "getprop ro.build.version.sdk",
        "cat /proc/loadavg 2>/dev/null",
        "dumpsys battery",
    ]
    cpufreq = (
        'for d in /sys/devices/system/cpu/cpufreq/policy*; do '
        '[ -d "$d" ] || continue; n=${d##*/}; '
        'cur=$(cat "$d/scaling_cur_freq" 2>/dev/null); '
        'cpus=$(cat "$d/related_cpus" 2>/dev/null | tr -s " " ","); '
        'hwmax=$(cat "$d/cpuinfo_max_freq" 2>/dev/null); '
        'echo "$n|$cur|$cpus|$hwmax"; done'
    )
    shell_cmds.append(cpufreq)
    return [adb_shell_cmd(serial, c) for c in shell_cmds]


def run_adb_snapshot(serial, device_model):
    snap = {"props": {}, "battery": {}, "policies": []}
    def sh(cmd):
        r = subprocess.run(adb_shell_cmd(serial, cmd), capture_output=True, text=True)
        return r.returncode, (r.stdout or "").strip()
    rc, out = sh("getprop ro.product.model"); snap["props"]["ro.product.model"] = out if rc == 0 and out else None
    for key in ("ro.product.device", "ro.product.board", "ro.board.platform",
                "ro.build.fingerprint", "ro.build.version.release", "ro.build.version.sdk"):
        rc, out = sh(f"getprop {key}")
        snap["props"][key] = out if rc == 0 and out else None
    rc, out = sh("dumpsys battery")
    if rc == 0:
        for key, name in (("level", "level_percent"), ("temperature", "temperature_tenths_c"), ("status", "status")):
            m = re.search(rf"^\s*{key}:\s*(-?\d+)\s*$", out, re.MULTILINE)
            snap["battery"][name] = int(m.group(1)) if m else None
    cpufreq = (
        'for d in /sys/devices/system/cpu/cpufreq/policy*; do '
        '[ -d "$d" ] || continue; n=${d##*/}; '
        'cur=$(cat "$d/scaling_cur_freq" 2>/dev/null); '
        'cpus=$(cat "$d/related_cpus" 2>/dev/null | tr -s " " ","); '
        'hwmax=$(cat "$d/cpuinfo_max_freq" 2>/dev/null); '
        'echo "$n|$cur|$cpus|$hwmax"; done'
    )
    rc, out = sh(cpufreq)
    if rc == 0:
        for line in out.splitlines():
            parts = line.strip().split("|")
            while len(parts) < 4:
                parts.append("")
            policy, cur, cpus, hwmax = parts[:4]
            m = re.search(r"(\d+)$", policy)
            cluster = int(m.group(1)) if m else None
            for c in [x for x in cpus.split(",") if x]:
                try:
                    snap["policies"].append({
                        "cpu": int(c), "cluster": cluster,
                        "max_khz": int(hwmax) if re.fullmatch(r"\d+", hwmax or "") else None,
                    })
                except ValueError:
                    pass
    return snap


def android_cores(snapshot):
    if not snapshot.get("policies"):
        return None
    return sorted(
        [{"cpu": c["cpu"], "mpidr": None, "cluster": c["cluster"], "part": None, "max_khz": c["max_khz"]}
         for c in snapshot["policies"]],
        key=lambda c: c["cpu"],
    )


def build_rt(record, wl):
    if record["backend"].startswith("llama.cpp"):
        return "llama.cpp-cpu", "cpu"
    if record["backend"] == "ounpu-accelerated":
        return "android-ounpu-accelerated", "accelerated"
    return "android-ounpu-cpu", "cpu"


def ext_run_to_record(r, idx):
    for key in ("prefill_ns", "ttft_ns", "token_latencies_ns", "generated"):
        if key not in r:
            die(f"device adapter RUN line {idx} missing {key}")
    lat = r["token_latencies_ns"]
    gen = r["generated"]
    if not isinstance(lat, list) or not all(isinstance(x, int) and x >= 0 for x in lat):
        die(f"device adapter RUN {idx}: token_latencies_ns must be ints")
    if not isinstance(gen, list) or not all(isinstance(x, int) and 0 <= x < 2**32 for x in gen):
        die(f"device adapter RUN {idx}: generated must be u32 token ids")
    def opt(key):
        v = r.get(key)
        return v if isinstance(v, int) else None
    return {
        "prefill_ns": int(r["prefill_ns"]),
        "ttft_ns": int(r["ttft_ns"]),
        "token_latencies_ns": lat,
        "generated": gen,
        "temperature_start_mc": opt("temperature_start_mc"),
        "temperature_end_mc": opt("temperature_end_mc"),
        "temperature_min_mc": opt("temperature_min_mc"),
        "temperature_max_mc": opt("temperature_max_mc"),
        "temperature_samples": int(r.get("temperature_samples", 0) or 0),
        "cpu_khz_start": opt("cpu_khz_start"),
        "cpu_khz_end": opt("cpu_khz_end"),
        "cpu_khz_min": opt("cpu_khz_min"),
        "cpu_khz_max": opt("cpu_khz_max"),
        "cpu_khz_samples": int(r.get("cpu_khz_samples", 0) or 0),
        "cancelled": bool(r.get("cancelled", False)),
    }


def build_android_record(wl, info, raw_runs, snapshot, binary_sha, campaign, evidence, failure=None):
    runner, variant = build_rt({"backend": info.get("backend", "unknown")}, wl)
    if failure is not None:
        runner = None  # fixed by caller before write
    dev = parse_snapshot_outputs(snapshot)
    is_emulated = dev["emulator"]
    ev = "emulated" if is_emulated else "physical-device"
    runs = [ext_run_to_record(r, i) for i, r in enumerate(raw_runs)]
    required_info = ["backend", "weight_bytes", "kv_cache_bytes", "scratch_bytes", "cpu_features"]
    missing = [k for k in required_info if k not in info]
    if failure is None and missing:
        die(f"device adapter INFO line missing required keys: {missing}")
    cfg = {
        "prompt_tokens": wl["prompt_tokens"],
        "output_tokens": wl["output_tokens"],
        "context_len": wl["context_len"],
        "workers": wl["workers"],
        "warmup_runs": wl["warmup_runs"],
        "measured_runs": wl["measured_runs"],
        "sampler": wl["sampler"],
        "stop_at_eos": wl["stop_at_eos"],
        "ui_enabled": False,
    }
    cpu = info.get("cpu_features", {})
    device = info.get("device") or ("android-emulator" if is_emulated else dev["device"])
    hw_variant = info.get("hardware_variant") or dev["hardware_variant"]
    backend_name = info["backend"] if failure is None else info.get("backend", "unavailable")
    return {
        "schema_version": 2,
        "device": device,
        "hardware_variant": hw_variant,
        "boot_env": "android-hosted",
        "firmware": info.get("firmware"),
        "git_commit": "external",
        "build_id": info.get("build_id", "external-adapter"),
        "compiler": info.get("compiler", "unknown"),
        "target_features": info.get("target_features", "unknown"),
        "cpu_features": {
            "neon": bool(cpu.get("neon", False)),
            "fp16": bool(cpu.get("fp16", False)),
            "dotprod": bool(cpu.get("dotprod", False)),
            "i8mm": bool(cpu.get("i8mm", False)),
            "sve": bool(cpu.get("sve", False)),
        },
        "backend": backend_name,
        "model_sha256": wl["model_sha256"],
        "model_arch": wl["architecture"],
        "quantization": wl["quantization"],
        "prompt_sha256": wl["prompt_sha256"],
        "config": cfg,
        "model_load_ns": info.get("model_load_ns") if isinstance(info.get("model_load_ns"), int) else None,
        "engine_init_ns": info.get("engine_init_ns") if isinstance(info.get("engine_init_ns"), int) else None,
        "weight_bytes": int(info.get("weight_bytes", 0)),
        "kv_cache_bytes": int(info.get("kv_cache_bytes", 0)),
        "scratch_bytes": int(info.get("scratch_bytes", 0)),
        "peak_engine_alloc_bytes": info.get("peak_engine_alloc_bytes") if isinstance(info.get("peak_engine_alloc_bytes"), int) else None,
        "system_available_bytes": info.get("system_available_bytes") if isinstance(info.get("system_available_bytes"), int) else None,
        "runs": runs,
        "energy_method": "not-measured",
        "energy_boundary": None,
        "energy_joules": None,
        "evidence": ev,
        "failure": failure,
        "provenance": base_provenance(
            ev, wl["model_sha256"], wl["prompt_sha256"], campaign,
            binary_sha, android_cores(snapshot),
            environment_class="android_emulator" if is_emulated else "android_physical_userspace",
            context_len=wl["context_len"],
            workers=wl["workers"],
            backend=backend_name,
            backend_fallback=info.get("backend_fallback") if isinstance(info.get("backend_fallback"), bool) else None,
            weight_layout=info.get("weight_layout"),
            cpu_affinity=info.get("cpu_affinity"),
            thermal_sensor=info.get("thermal_sensor"),
            thermal_boundary=info.get("thermal_boundary"),
        ),
        "workload": None,
    }


def cmd_android(opts, runner_kind):
    # runner_kind: "llamacpp" | "ounpu"
    if runner_kind == "llamacpp":
        runner = "android-llamacpp-cpu"
        variant = "cpu"
        accelerated = False
    else:
        runner = "android-ounpu-accelerated" if opts.mode == "accelerated" else "android-ounpu-cpu"
        variant = opts.mode
        accelerated = opts.mode == "accelerated"
    try:
        opts.serial = device_guard.resolve_serial(opts.serial, "bench-harness")
    except device_guard.DeviceError as exc:
        die(str(exc))
    if not opts.device_bin:
        die("--device-bin <device path> is required (adapter binary already provisioned on the device; this harness never pushes or writes device storage)")
    wl = load_workload(opts.workload, require_model=False)
    model_base = os.path.basename(wl["model_path"])
    device_model = opts.device_model or f"/data/local/tmp/{model_base}"
    out = opts.out or default_out(runner, wl)
    campaign = opts.campaign or f"phase18-{runner}-{datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%SZ')}"
    remote = [
        opts.device_bin, "--model", device_model,
        "--prompt-tokens", ",".join(str(t) for t in wl["prompt_tokens"]),
        "--gen", str(wl["output_tokens"]),
        "--ctx", str(wl["context_len"]),
        "--threads", str(wl["workers"]),
        "--reps", str(wl["measured_runs"]),
        "--warmup", str(wl["warmup_runs"]),
        "--load-mode", wl["load_mode"],
        "--format", "bmllm-ext-v1",
    ]
    if accelerated:
        remote.append("--accelerated")
    probe_cmd = 'ls /dev/fastrpc* 2>/dev/null; echo BMLLM-ACCEL-PROBE-DONE'
    if opts.dry_run:
        log(f"[dry-run] {runner} (Android; PENDING device window; read-only adb commands only):")
        log("  " + shlex.join(["adb", "-s", opts.serial, "get-state"]))
        for cmd in android_snapshot_plan(opts.serial, device_model):
            log("  " + shlex.join(cmd))
        log("  " + shlex.join(adb_shell_cmd(opts.serial, f"sha256sum {shlex.quote(opts.device_bin)}")))
        if accelerated:
            log("  # probe accelerated backend availability:")
            log("  " + shlex.join(adb_shell_cmd(opts.serial, probe_cmd)))
        log("  " + shlex.join(adb_shell_cmd(opts.serial, shlex.join(remote))))
        if accelerated:
            log("[dry-run] if the probe lists no /dev/fastrpc* node, the runner records a schema-valid "
                "unavailable record (failure=\"unavailable: ...\", runs=[]) instead of running.")
        log(f"[dry-run] output record: {out}")
        log(f"[dry-run] device adapter must emit BMLLM-EXT-INFO/RUN/END JSON lines (see docs/phase18/benchmark-harness.md)")
        return

    if not shutil.which("adb"):
        die("adb not found (Android runs are PENDING a device window; use --dry-run offline)")
    rc = subprocess.run(adb_base(opts.serial) + ["get-state"], capture_output=True, text=True)
    if rc.returncode != 0 or rc.stdout.strip() != "device":
        die(f"adb device {opts.serial!r} is not in 'device' state")
    try:
        device_guard.verify_android_device(opts.serial, "bench-harness")
    except device_guard.DeviceError as exc:
        die(str(exc))

    def sh(cmd, check=True):
        r = subprocess.run(adb_shell_cmd(opts.serial, cmd), capture_output=True, text=True)
        if check and r.returncode != 0:
            raise RuntimeError(f"adb shell failed ({r.returncode}): {cmd}\n{r.stdout}\n{r.stderr}")
        return r.returncode, (r.stdout or "")

    model_sha_dev = sh(f"sha256sum {shlex.quote(device_model)}")[1].split()
    if not model_sha_dev or model_sha_dev[0] != wl["model_sha256"]:
        die(f"on-device model SHA-256 does not match workload ({model_sha_dev[:1]} vs {wl['model_sha256']})")
    bin_sha_dev = sh(f"sha256sum {shlex.quote(opts.device_bin)}")[1].split()
    binary_sha = bin_sha_dev[0] if bin_sha_dev and re.fullmatch(r"[0-9a-f]{64}", bin_sha_dev[0]) else None
    snapshot = run_adb_snapshot(opts.serial, device_model)

    if accelerated:
        rc, probe_out = sh(probe_cmd, check=False)
        fastrpc_nodes = [ln.strip() for ln in probe_out.splitlines()
                         if ln.strip().startswith("/dev/fastrpc")]
        if not fastrpc_nodes:
            reason = "no Qualcomm FastRPC DSP device node (/dev/fastrpc*) exposed on this Android build"
            record = build_android_record(
                wl, {"backend": "unavailable"}, [], snapshot, binary_sha,
                campaign, None, failure=f"unavailable: {reason}",
            )
            add_workload(record, wl, runner, variant)
            write_record(out, record, opts)
            log(f"bench-harness: {runner} unavailable: {reason}")
            return

    rc, output = sh(shlex.join(remote), check=False)
    info, raw_runs, end = {}, [], None
    for line in output.splitlines():
        line = line.strip()
        if line.startswith("BMLLM-EXT-INFO "):
            try:
                info.update(json.loads(line[len("BMLLM-EXT-INFO "):]))
            except json.JSONDecodeError as exc:
                die(f"bad BMLLM-EXT-INFO line: {exc}")
        elif line.startswith("BMLLM-EXT-RUN "):
            try:
                raw_runs.append(json.loads(line[len("BMLLM-EXT-RUN "):]))
            except json.JSONDecodeError as exc:
                die(f"bad BMLLM-EXT-RUN line: {exc}")
        elif line.startswith("BMLLM-EXT-END "):
            try:
                end = json.loads(line[len("BMLLM-EXT-END "):])
            except json.JSONDecodeError as exc:
                die(f"bad BMLLM-EXT-END line: {exc}")
    if rc != 0 or (end is not None and end.get("ok") is False):
        die(f"device adapter failed (rc={rc}): {output[-2000:]}")
    if not info or "backend" not in info:
        die("device adapter produced no BMLLM-EXT-INFO with backend")
    if len(raw_runs) != wl["measured_runs"]:
        die(f"device adapter produced {len(raw_runs)} runs, workload expects {wl['measured_runs']}")
    for i, r in enumerate(raw_runs):
        if len(r.get("token_latencies_ns", [])) != max(0, len(r.get("generated", [])) - 1):
            die(f"device adapter RUN {i}: token_latencies_ns length != generated-1")
        if not wl["stop_at_eos"] and len(r.get("generated", [])) != wl["output_tokens"]:
            die(f"device adapter RUN {i}: generated token count != workload output_tokens")
    record = build_android_record(wl, info, raw_runs, snapshot, binary_sha, campaign, None)
    add_workload(record, wl, runner, variant)
    write_record(out, record, opts)


# ---------------------------------------------------------------- dispatch

def main():
    if not ARGV:
        die("usage: tools/bench-harness.sh <host|baremetal|android-llamacpp|android-ounpu> [options]")
    sub = ARGV[0]
    opts = parse_opts(ARGV[1:])
    if sub == "host":
        cmd_host(opts)
    elif sub == "baremetal":
        cmd_baremetal(opts)
    elif sub == "android-llamacpp":
        cmd_android(opts, "llamacpp")
    elif sub == "android-ounpu":
        cmd_android(opts, "ounpu")
    elif sub == "workload":
        wl = load_workload(opts.workload, require_model=False)
        log(json.dumps({k: v for k, v in wl.items() if k != "prompt_tokens"}, indent=2, sort_keys=True))
        log(f"prompt_tokens: {len(wl['prompt_tokens'])} ids ({wl['prompt_sha256']})")
    else:
        die(f"unknown subcommand: {sub}")


if __name__ == "__main__":
    main()
PYHARNESS
