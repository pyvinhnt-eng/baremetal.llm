#!/usr/bin/env python3
"""Phase 22 reproducible benchmark driver (python3 standard library only).

This is a *driver*, not a campaign.  It wraps the existing bench harness for
host-bmllm, detects a CPU-only llama.cpp build for host-llamacpp, and prints
(never executes) the exact commands for android-* and baremetal-* targets.
The driver never invokes adb or fastboot.

Rules enforced:
  * one model SHA-256 for every target;
  * one canonical prompt token-id list per prompt length (32, 128, 512 and
    2048 by default), derived deterministically from the fixed corpus text
    with the model tokenizer (llama-tokenize), and checked against every
    measured target record;
  * identical context length, worker count, phase generation length and
    sampler for every target;
  * alternating target order on each of N repeats (default 5);
  * commit, dirty flag and host load average recorded before every run, and
    the run is refused when the 1-minute load average exceeds --max-load;
  * cold start, warm start, short burst and sustained phases are separate;
  * raw.jsonl plus summary.json/summary.txt with median, min, max and spread;
  * a comparison says faster/slower only when [min, max] ranges do not
    overlap, otherwise "within spread";
  * missing metrics are null with a reason and are never estimated.

A --smoke run is labelled SMOKE RUN - NOT A RESULT everywhere and is never a
measurement result.
"""
from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import os
import re
import shlex
import shutil
import statistics
import struct
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Dict, Iterable, List, Optional, Tuple

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_CORPUS = ROOT / "benchmarks" / "prompts" / "benchmark_corpus.txt"
DEFAULT_PROMPTS = [32, 128, 512, 2048]
ALL_PHASES = ["cold_start", "warm_start", "short_burst", "sustained"]
DEFAULT_TARGETS = [
    "host-bmllm",
    "host-llamacpp",
    "android-llamacpp",
    "android-ounpu-cpu",
    "android-ounpu-accelerated",
    "baremetal-alioth",
    "baremetal-qemu",
]
SCHEMA = "phase22-bench-v1"
# One or two runs say nothing about the spread.
MIN_COMPARE_RUNS = 3
SMOKE_LABEL = "SMOKE RUN - NOT A RESULT (driver verification only)"

PHASE_PRIMARY = {
    "cold_start": "startup_ms",
    "warm_start": "warm_start_ms",
    "short_burst": "short_burst_tok_s",
    "sustained": "sustained_tok_s",
}
PHASE_METRICS = {
    "cold_start": ["startup_ms", "model_load_ms", "engine_init_ms", "ttft_ms", "prefill_tok_s"],
    "warm_start": ["warm_start_ms", "ttft_ms", "prefill_tok_s"],
    "short_burst": ["short_burst_tok_s", "prefill_tok_s", "decode_tok_s"],
    "sustained": ["sustained_tok_s", "prefill_tok_s", "decode_tok_s", "ttft_ms"],
}
# True means higher is better; False means lower is better.
METRIC_DIRECTIONS = {
    "startup_ms": False,
    "model_load_ms": False,
    "engine_init_ms": False,
    "warm_start_ms": False,
    "ttft_ms": False,
    "prefill_tok_s": True,
    "decode_tok_s": True,
    "short_burst_tok_s": True,
    "sustained_tok_s": True,
}

GGML_TYPE_NAMES = {
    0: "f32", 1: "f16", 2: "q4_0", 3: "q4_1", 6: "q5_0", 7: "q5_1",
    8: "q8_0", 9: "q8_1", 10: "q2_k", 11: "q3_k", 12: "q4_k", 13: "q5_k",
    14: "q6_k", 15: "q8_k", 16: "iq2_xxs", 17: "iq2_xs", 18: "iq3_xxs",
    19: "iq1_s", 20: "iq4_nl", 21: "iq3_s", 22: "iq2_s", 23: "iq4_xs",
    24: "i8", 25: "i16", 26: "i32", 27: "i64", 28: "f64", 29: "iq1_m",
    30: "bf16", 34: "tq1_0", 35: "tq2_0",
}


class DriverError(Exception):
    pass


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def prompt_sha256(token_ids: Iterable[int]) -> str:
    h = hashlib.sha256()
    for tok in token_ids:
        h.update(struct.pack("<I", int(tok)))
    return h.hexdigest()


def build_prompt(cycle: List[int], bos: Optional[int], target_len: int) -> List[int]:
    """Mirror crates/benchmark/src/prompt.rs::build_prompt."""
    if target_len < 0:
        raise DriverError("prompt length must be non-negative")
    if target_len == 0:
        return []
    out: List[int] = []
    if bos is not None:
        out.append(int(bos))
    if not cycle:
        return out[:target_len]
    i = 0
    while len(out) < target_len:
        out.append(int(cycle[i]))
        i += 1
        if i == len(cycle):
            i = 0
    return out


class _Reader:
    def __init__(self, fh):
        self.fh = fh

    def read(self, n: int) -> bytes:
        data = self.fh.read(n)
        if len(data) != n:
            raise DriverError(f"unexpected EOF while reading GGUF ({len(data)} of {n} bytes)")
        return data

    def u32(self) -> int:
        return struct.unpack("<I", self.read(4))[0]

    def u64(self) -> int:
        return struct.unpack("<Q", self.read(8))[0]

    def string(self) -> str:
        n = self.u64()
        return self.read(n).decode("utf-8", "replace")

    def skip_value(self, ty: int) -> None:
        sizes = {0: 1, 1: 1, 2: 2, 3: 2, 4: 4, 5: 4, 6: 4, 7: 1, 10: 8, 11: 8, 12: 8}
        if ty in sizes:
            self.read(sizes[ty])
        elif ty == 8:
            self.read(self.u64())
        elif ty == 9:
            ety = self.u32()
            n = self.u64()
            if ety in sizes:
                self.read(n * sizes[ety])
            elif ety == 8:
                for _ in range(n):
                    self.read(self.u64())
            else:
                for _ in range(n):
                    self.skip_value(ety)
        else:
            raise DriverError(f"unknown GGUF metadata value type {ty}")

    def value(self, ty: int) -> Any:
        fmts = {0: "<B", 1: "<b", 2: "<H", 3: "<h", 4: "<I", 5: "<i",
                6: "<f", 7: "<B", 10: "<Q", 11: "<q", 12: "<d"}
        if ty in fmts:
            return struct.unpack(fmts[ty], self.read(struct.calcsize(fmts[ty])))[0]
        if ty == 8:
            return self.string()
        if ty == 9:
            ety = self.u32()
            n = self.u64()
            return [self.value(ety) for _ in range(n)]
        raise DriverError(f"unknown GGUF metadata value type {ty}")


def parse_gguf_info(path: Path) -> Dict[str, Any]:
    """Read only model architecture, max context and tensor quantization names."""
    with open(path, "rb") as fh:
        r = _Reader(fh)
        if r.read(4) != b"GGUF":
            raise DriverError(f"not a GGUF file: {path}")
        version = r.u32()
        if version not in (1, 2, 3):
            raise DriverError(f"unsupported GGUF version {version} in {path}")
        n_tensors = r.u64()
        n_kv = r.u64()
        meta: Dict[str, Any] = {}
        wanted = {
            "general.architecture",
            "llama.context_length",
            "qwen35.context_length",
            "granitemoe.context_length",
        }
        for _ in range(n_kv):
            key = r.string()
            ty = r.u32()
            if key in wanted:
                meta[key] = r.value(ty)
            else:
                r.skip_value(ty)
        types = set()
        for _ in range(n_tensors):
            r.string()
            n_dims = r.u32()
            for _ in range(n_dims):
                r.u64()
            types.add(r.u32())
            r.u64()  # tensor offset
    quant = ",".join(sorted(GGML_TYPE_NAMES.get(t, f"type_{t}") for t in types)) or "unknown"
    arch = str(meta.get("general.architecture") or "llama")
    max_seq = meta.get(f"{arch}.context_length")
    return {
        "quantization": quant,
        "architecture": arch,
        "max_seq_len": int(max_seq) if isinstance(max_seq, int) else None,
    }


def _last_tokenize_ids(stdout: str) -> List[int]:
    for line in reversed(stdout.splitlines()):
        text = line.strip()
        if text.startswith("[") and text.endswith("]"):
            try:
                ids = json.loads(text)
            except json.JSONDecodeError as exc:
                raise DriverError(f"bad llama-tokenize JSON: {exc}")
            if isinstance(ids, list) and all(isinstance(x, int) for x in ids):
                return ids
    raise DriverError("llama-tokenize produced no token id list")


def load_canonical_prompts(
    model: Path,
    corpus: Path,
    lengths: List[int],
    tokenize_bin: Optional[str] = None,
    manifest_path: Optional[str] = None,
) -> Dict[str, Any]:
    """Build the one canonical token-id list for every prompt length.

    llama-tokenize without --no-bos equals bmllm's build_prompt over one full
    corpus cycle: BOS (when the model adds one) followed by the corpus token
    cycle.  --no-bos gives that cycle alone, so repeat/truncate mirrors
    crates/benchmark/src/prompt.rs exactly.
    """
    if not corpus.is_file():
        raise DriverError(f"fixed prompt corpus not found: {corpus}")
    corpus_sha = sha256_file(corpus)
    if manifest_path:
        try:
            manifest = json.loads(Path(manifest_path).read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            raise DriverError(f"cannot read prompt manifest {manifest_path}: {exc}")
        if manifest.get("corpus_sha256") and manifest["corpus_sha256"] != corpus_sha:
            raise DriverError(
                f"prompt manifest corpus_sha256 {manifest['corpus_sha256']} does not match "
                f"fixed text {corpus} ({corpus_sha})"
            )
        raw_prompts = manifest.get("prompts") or {}
        prompts: Dict[int, List[int]] = {}
        for n in lengths:
            ids = raw_prompts.get(str(n), raw_prompts.get(n))
            if not isinstance(ids, list) or len(ids) != n:
                raise DriverError(f"prompt manifest missing exact {n}-token id list")
            if not all(isinstance(t, int) and 0 <= t < 2**32 for t in ids):
                raise DriverError(f"prompt manifest {n}-token list contains invalid ids")
            prompts[n] = [int(t) for t in ids]
        return {
            "source": "prompt-manifest",
            "manifest": str(manifest_path),
            "corpus": str(corpus),
            "corpus_sha256": corpus_sha,
            "cycle": None,
            "bos": None,
            "prompts": prompts,
            "prompt_sha256": {str(n): prompt_sha256(prompts[n]) for n in lengths},
        }

    exe = tokenize_bin or os.environ.get("PHASE22_TOKENIZE_BIN") or shutil.which("llama-tokenize")
    if not exe:
        raise DriverError(
            "llama-tokenize not found (needed to derive canonical token ids from the fixed "
            "text); install llama.cpp tools, pass --tokenize-bin, or pass --prompt-manifest"
        )
    base = [exe, "-m", str(model), "-f", str(corpus), "--ids"]
    try:
        no_bos_proc = subprocess.run(base + ["--no-bos"], capture_output=True, text=True, timeout=120)
        default_proc = subprocess.run(base, capture_output=True, text=True, timeout=120)
    except OSError as exc:
        raise DriverError(f"cannot run llama-tokenize ({exe}): {exc}")
    if no_bos_proc.returncode != 0:
        raise DriverError(f"llama-tokenize --no-bos failed: {no_bos_proc.stderr.strip()[-500:]}")
    if default_proc.returncode != 0:
        raise DriverError(f"llama-tokenize failed: {default_proc.stderr.strip()[-500:]}")
    cycle = _last_tokenize_ids(no_bos_proc.stdout)
    default_ids = _last_tokenize_ids(default_proc.stdout)
    if not cycle:
        raise DriverError("fixed prompt corpus tokenized to zero tokens")
    if default_ids == cycle:
        bos = None
    elif len(default_ids) == len(cycle) + 1 and default_ids[1:] == cycle:
        bos = default_ids[0]
    else:
        raise DriverError(
            "cannot reconcile llama-tokenize with/without BOS: default output is neither "
            "the corpus cycle nor BOS + corpus cycle"
        )
    prompts = {n: build_prompt(cycle, bos, n) for n in lengths}
    return {
        "source": "llama-tokenize",
        "tokenize_bin": exe,
        "corpus": str(corpus),
        "corpus_sha256": corpus_sha,
        "cycle": cycle,
        "bos": bos,
        "prompts": prompts,
        "prompt_sha256": {str(n): prompt_sha256(prompts[n]) for n in lengths},
    }


def phase_specs(gen: int, short_burst_gen: int) -> Dict[str, Dict[str, Any]]:
    return {
        "cold_start": {"warmup": 0, "gen": 1, "load_mode": "cold"},
        "warm_start": {"warmup": 1, "gen": 1, "load_mode": "warm"},
        "short_burst": {"warmup": 1, "gen": int(short_burst_gen), "load_mode": "warm"},
        "sustained": {"warmup": 1, "gen": int(gen), "load_mode": "warm"},
    }


def toml_str(value: str) -> str:
    return json.dumps(str(value), ensure_ascii=False)


def write_workload(
    path: Path,
    cfg: "Config",
    phase: str,
    prompt_len: int,
) -> Path:
    spec = cfg.phase_specs[phase]
    ids = cfg.prompts[prompt_len]
    lines = [
        "# Generated by tools/bench/phase22.py; consumed by tools/bench-harness.sh.",
        "schema_version = 1",
        f"name = {toml_str(f'phase22-{phase}-p{prompt_len}')}",
        "",
        "[model]",
        f"file = {toml_str(str(cfg.model))}",
        f"sha256 = {toml_str(cfg.model_sha256)}",
        f"quantization = {toml_str(cfg.quantization)}",
        f"architecture = {toml_str(cfg.architecture)}",
        "",
        "[workload]",
        "prompt_tokens = [" + ", ".join(str(t) for t in ids) + "]",
        f"context_len = {int(cfg.context_len)}",
        f"output_tokens = {int(spec['gen'])}",
        f"workers = {int(cfg.workers)}",
        'affinity = "platform-default"',
        f"load_mode = {toml_str(spec['load_mode'])}",
        f"warmup_runs = {int(spec['warmup'])}",
        "measured_runs = 1",
        "stop_at_eos = false",
        "ui_enabled = false",
        "",
        "[sampler]",
        "temperature = 0.0",
        "top_k = 0",
        "top_p = 1.0",
        "seed = 0",
        "",
        "[preconditions]",
        'thermal = "host load average below --max-load; device runs remain PENDING a window"',
        'battery = "not applicable on host; device preconditions unchanged in bench-harness"',
        "",
    ]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines), encoding="utf-8")
    return path


def git_info(root: Path) -> Tuple[Optional[str], Optional[bool], str]:
    try:
        commit = subprocess.run(
            ["git", "-C", str(root), "rev-parse", "HEAD"],
            capture_output=True, text=True, timeout=30,
        )
        if commit.returncode != 0:
            return None, None, f"git rev-parse failed: {commit.stderr.strip()[-200:]}"
        status = subprocess.run(
            ["git", "-C", str(root), "status", "--porcelain"],
            capture_output=True, text=True, timeout=30,
        )
        if status.returncode != 0:
            return commit.stdout.strip(), None, f"git status failed: {status.stderr.strip()[-200:]}"
        return commit.stdout.strip(), bool(status.stdout.strip()), ""
    except (OSError, subprocess.SubprocessError) as exc:
        return None, None, f"git unavailable: {exc}"


def read_loadavg_default() -> Optional[List[float]]:
    try:
        values = os.getloadavg()
    except OSError:
        return None
    return [float(values[0]), float(values[1]), float(values[2])]


def validate_record_identity(
    record: Dict[str, Any],
    model_sha256: str,
    prompt_ids: List[int],
    context_len: int,
    workers: int,
    output_tokens: int,
) -> List[str]:
    errors: List[str] = []
    if record.get("model_sha256") != model_sha256:
        errors.append(
            f"model_sha256 mismatch: record {record.get('model_sha256')!r}, expected {model_sha256}"
        )
    cfg = record.get("config") if isinstance(record.get("config"), dict) else {}
    actual_prompt = cfg.get("prompt_tokens")
    if actual_prompt != prompt_ids:
        if isinstance(actual_prompt, list) and isinstance(prompt_ids, list):
            if len(actual_prompt) != len(prompt_ids):
                errors.append(
                    f"prompt token count differs: record {len(actual_prompt)}, canonical {len(prompt_ids)}"
                )
            else:
                first = next((i for i, (a, b) in enumerate(zip(actual_prompt, prompt_ids)) if a != b), None)
                errors.append(f"prompt token ids differ from canonical fixed-text prompt at index {first}")
        else:
            errors.append("record config.prompt_tokens is missing")
    if cfg.get("context_len") != context_len:
        errors.append(f"context_len mismatch: record {cfg.get('context_len')!r}, expected {context_len}")
    if cfg.get("workers") != workers:
        errors.append(f"workers mismatch: record {cfg.get('workers')!r}, expected {workers}")
    if cfg.get("output_tokens") != output_tokens:
        errors.append(f"output_tokens mismatch: record {cfg.get('output_tokens')!r}, expected {output_tokens}")
    if record.get("prompt_sha256") != prompt_sha256(prompt_ids):
        errors.append("record prompt_sha256 differs from canonical prompt token hash")
    return errors


def _median_or_none(values: List[float]) -> Optional[float]:
    return float(statistics.median(values)) if values else None


def derive_bmllm_metrics(
    record: Dict[str, Any],
    phase: str,
    prompt_len: int,
) -> Tuple[Dict[str, Optional[float]], Dict[str, str]]:
    metrics: Dict[str, Optional[float]] = {m: None for m in PHASE_METRICS[phase]}
    missing: Dict[str, str] = {}

    def put(name: str, value: Optional[float], reason: str) -> None:
        if value is None:
            metrics[name] = None
            missing[name] = reason
        else:
            metrics[name] = float(value)

    def fill_all(reason: str) -> Tuple[Dict[str, Optional[float]], Dict[str, str]]:
        for m in PHASE_METRICS[phase]:
            metrics[m] = None
            missing[m] = reason
        return metrics, missing

    failure = record.get("failure")
    if failure:
        return fill_all(f"target failure: {failure}")
    runs = record.get("runs")
    if not isinstance(runs, list) or not runs:
        return fill_all("record has no measured runs")

    model_load_ns = record.get("model_load_ns")
    engine_init_ns = record.get("engine_init_ns")
    model_load_ms = float(model_load_ns) / 1e6 if isinstance(model_load_ns, (int, float)) and model_load_ns >= 0 else None
    engine_init_ms = float(engine_init_ns) / 1e6 if isinstance(engine_init_ns, (int, float)) and engine_init_ns >= 0 else None

    prefill_vals: List[float] = []
    ttft_vals: List[float] = []
    decode_vals: List[float] = []
    burst_vals: List[float] = []
    startup_vals: List[float] = []
    want_prefill = "prefill_tok_s" in PHASE_METRICS[phase]
    want_ttft = "ttft_ms" in PHASE_METRICS[phase]
    want_decode = "decode_tok_s" in PHASE_METRICS[phase]
    want_burst = "short_burst_tok_s" in PHASE_METRICS[phase]
    want_startup = "startup_ms" in PHASE_METRICS[phase]

    for run in runs:
        if not isinstance(run, dict):
            continue
        prefill_ns = run.get("prefill_ns")
        ttft_ns = run.get("ttft_ns")
        lats = run.get("token_latencies_ns") or []
        lats = [x for x in lats if isinstance(x, (int, float)) and x >= 0]
        gen = run.get("generated") or []
        if want_prefill and isinstance(prefill_ns, (int, float)) and prefill_ns > 0:
            prefill_vals.append(prompt_len * 1e9 / float(prefill_ns))
        if want_ttft and isinstance(ttft_ns, (int, float)) and ttft_ns >= 0:
            ttft_vals.append(float(ttft_ns) / 1e6)
        if want_startup and isinstance(ttft_ns, (int, float)) and model_load_ns is not None and engine_init_ns is not None:
            startup_vals.append((float(model_load_ns) + float(engine_init_ns) + float(ttft_ns)) / 1e6)
        total_ns = (
            float(ttft_ns) + float(sum(lats))
            if isinstance(ttft_ns, (int, float)) and ttft_ns >= 0
            else None
        )
        if want_decode and lats:
            s = float(sum(lats))
            if s > 0:
                decode_vals.append(len(lats) * 1e9 / s)
        if want_burst and total_ns is not None and total_ns > 0:
            generated = len(gen) if isinstance(gen, list) and gen else (len(lats) + 1 if lats else 0)
            if generated > 0:
                burst_vals.append(generated * 1e9 / total_ns)

    if "model_load_ms" in metrics:
        put("model_load_ms", model_load_ms, "record model_load_ns is null")
    if "engine_init_ms" in metrics:
        put("engine_init_ms", engine_init_ms, "record engine_init_ns is null")
    if "ttft_ms" in metrics:
        put("ttft_ms", _median_or_none(ttft_vals), "record has no ttft_ns measurement")
    if "prefill_tok_s" in metrics:
        put("prefill_tok_s", _median_or_none(prefill_vals), "record has no positive prefill_ns measurement")
    if "decode_tok_s" in metrics:
        put("decode_tok_s", _median_or_none(decode_vals),
            "record has no decode token latencies (output_tokens=1 or missing token_latencies_ns)")
    if "startup_ms" in metrics:
        put("startup_ms", _median_or_none(startup_vals),
            "record lacks model_load_ns, engine_init_ns or ttft_ns")
    if "warm_start_ms" in metrics:
        put("warm_start_ms", _median_or_none(ttft_vals), "record has no warm ttft_ns measurement")
    if "short_burst_tok_s" in metrics:
        put("short_burst_tok_s", _median_or_none(burst_vals),
            "record lacks ttft_ns or generated token count")
    if "sustained_tok_s" in metrics:
        put("sustained_tok_s", _median_or_none(decode_vals),
            "record has no decode token latencies to sustain a decode measurement")
    return metrics, missing


def metric_stats(values: List[float]) -> Dict[str, Any]:
    if not values:
        return {"n": 0, "median": None, "min": None, "max": None, "spread": None}
    return {
        "n": len(values),
        "median": float(statistics.median(values)),
        "min": float(min(values)),
        "max": float(max(values)),
        "spread": float(max(values) - min(values)),
    }


def compare_ranges(
    target_a: str,
    stats_a: Dict[str, Any],
    target_b: str,
    stats_b: Dict[str, Any],
    higher_is_better: bool,
) -> str:
    if not stats_a.get("n") or not stats_b.get("n"):
        reasons = []
        if not stats_a.get("n"):
            reasons.append(f"{target_a}: {stats_a.get('reason') or 'missing'}")
        if not stats_b.get("n"):
            reasons.append(f"{target_b}: {stats_b.get('reason') or 'missing'}")
        return "not compared: missing metric (" + "; ".join(reasons) + ")"
    if min(stats_a["n"], stats_b["n"]) < MIN_COMPARE_RUNS:
        return f"not compared: needs at least {MIN_COMPARE_RUNS} runs of each target"
    a_min, a_max, a_med = stats_a["min"], stats_a["max"], stats_a["median"]
    b_min, b_max, b_med = stats_b["min"], stats_b["max"], stats_b["median"]
    overlap = not (a_max < b_min or b_max < a_min)
    if overlap:
        return "within spread"
    a_wins = a_med > b_med if higher_is_better else a_med < b_med
    if a_wins:
        return f"{target_a} faster than {target_b}"
    return f"{target_a} slower than {target_b}"


EVIDENCE_LEVELS = ("physical-device", "emulated", "host-development")


def evidence_label(record: Any, fallback: str) -> str:
    """Evidence label from a record read, or the caller's fallback if absent.

    Only the three labels bmllm itself writes are accepted; anything else is
    refused so an unknown or hand-edited label cannot pass downstream filters.
    """
    if isinstance(record, dict):
        value = record.get("evidence")
        if isinstance(value, str) and value.strip():
            label = value.strip()
            if label not in EVIDENCE_LEVELS:
                raise DriverError(f"record has unknown evidence label: {label!r}")
            return label
    return fallback


@dataclass
class Config:
    root: Path
    model: Path
    model_sha256: str
    quantization: str
    architecture: str
    max_seq_len: Optional[int]
    corpus: Path
    corpus_sha256: str
    prompts: Dict[int, List[int]]
    prompt_sha256: Dict[str, str]
    prompt_source: str
    context_len: int
    workers: int
    gen: int
    short_burst_gen: int
    repeats: int
    max_load: float
    phases: List[str]
    phase_specs: Dict[str, Dict[str, Any]]
    targets: List[str]
    out_dir: Path
    smoke: bool
    commit: Optional[str]
    dirty: Optional[bool]
    git_note: str
    llamacpp_bin: Optional[str]
    serial: str
    timeout: float


def _rel(root: Path, path: Path) -> str:
    try:
        return str(path.resolve().relative_to(root.resolve()))
    except ValueError:
        return str(path)


class Target:
    name = "target"
    command_only = False

    def measure(self, driver: "Driver", job: Dict[str, Any], common: Dict[str, Any]) -> Dict[str, Any]:
        raise NotImplementedError


class HostBmllmTarget(Target):
    name = "host-bmllm"

    def measure(self, driver: "Driver", job: Dict[str, Any], common: Dict[str, Any]) -> Dict[str, Any]:
        cfg = driver.cfg
        phase = job["phase"]
        prompt_len = job["prompt_len"]
        repeat = job["repeat"]
        spec = cfg.phase_specs[phase]
        record_path = cfg.out_dir / "records" / f"host-bmllm-r{repeat}-{phase}-p{prompt_len}.json"
        record_path.parent.mkdir(parents=True, exist_ok=True)
        cmd = [
            "bash", str(cfg.root / "tools" / "bench-harness.sh"),
            "host", "--variant", "cpu",
            "--workload", str(job["workload_path"]),
            "--out", str(record_path),
        ]
        t0 = time.monotonic()
        try:
            proc = subprocess.run(
                cmd, cwd=str(cfg.root), capture_output=True, text=True, timeout=cfg.timeout,
            )
        except (OSError, subprocess.SubprocessError) as exc:
            result = driver.null_result(phase, f"bench-harness invocation failed: {exc}")
            result["duration_s"] = round(time.monotonic() - t0, 6)
            result["kind"] = "error"
            return result
        duration = round(time.monotonic() - t0, 6)
        if proc.returncode != 0:
            detail = (proc.stderr or proc.stdout or "").strip().splitlines()
            short = " | ".join(detail[-3:])[:600] if detail else f"exit {proc.returncode}"
            result = driver.null_result(phase, f"bench-harness host failed (exit {proc.returncode}): {short}")
            result["kind"] = "error"
            result["duration_s"] = duration
            result["command"] = shlex.join(cmd)
            return result
        try:
            record = json.loads(record_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            result = driver.null_result(phase, f"cannot read host-bmllm record: {exc}")
            result["kind"] = "error"
            result["duration_s"] = duration
            return result
        errors = validate_record_identity(
            record, cfg.model_sha256, cfg.prompts[prompt_len],
            cfg.context_len, cfg.workers, int(spec["gen"]),
        )
        fallback_evidence = "smoke" if cfg.smoke else "host-development"
        if errors:
            result = driver.null_result(phase, "refused: " + "; ".join(errors))
            result["kind"] = "refused"
            result["duration_s"] = duration
            result["raw_record"] = _rel(cfg.root, record_path)
            result["evidence"] = evidence_label(record, fallback_evidence)
            return result
        metrics, missing = derive_bmllm_metrics(record, phase, prompt_len)
        return {
            "kind": "measured",
            "metrics": metrics,
            "missing": missing,
            "duration_s": duration,
            "raw_record": _rel(cfg.root, record_path),
            "target_backend": record.get("backend"),
            "weight_layout": ((record.get("provenance") or {}).get("weight_layout") or {}).get("value"),
            "evidence": evidence_label(record, fallback_evidence),
            "evidence_level": record.get("evidence"),
        }


def _discover_llamacpp_bin(cfg: Config) -> Optional[str]:
    if cfg.llamacpp_bin:
        return cfg.llamacpp_bin
    for env_name in ("PHASE22_LLAMACPP_TOKENS_BIN", "PHASE22_LLAMACPP_BIN", "LLAMA_BENCH"):
        value = os.environ.get(env_name)
        if value:
            return value
    candidates = [
        cfg.root / "target" / "llamacpp-tokens",
    ]
    for candidate in candidates:
        if candidate.is_file() and os.access(candidate, os.X_OK):
            return str(candidate)
    return shutil.which("llamacpp-tokens")


# Backend names that must never appear in a CPU-only llama.cpp system_info.
FORBIDDEN_LLAMACPP_BACKENDS = re.compile(
    r"(?i)(?<![a-z0-9_])(metal|cuda|vulkan|sycl|opencl|blas|gpu|hip|kompute|musa|rpc)(?![a-z0-9_])"
)


def validate_llamacpp_payload(
    payload: Dict[str, Any],
    cfg: Config,
    phase: str,
    prompt_len: int,
) -> List[str]:
    errors: List[str] = []
    expected_hash = cfg.prompt_sha256[str(prompt_len)]
    if payload.get("prompt_sha256") != expected_hash:
        errors.append(
            f"prompt_sha256 mismatch: runner {payload.get('prompt_sha256')!r}, expected {expected_hash}"
        )
    if payload.get("context_len") != cfg.context_len:
        errors.append(
            f"context_len mismatch: runner {payload.get('context_len')!r}, expected {cfg.context_len}"
        )
    if payload.get("threads") != cfg.workers:
        errors.append(
            f"threads mismatch: runner {payload.get('threads')!r}, expected {cfg.workers}"
        )
    sysinfo = payload.get("system_info")
    if not isinstance(sysinfo, str) or not sysinfo.strip():
        errors.append("runner reports no llama.cpp system_info")
    else:
        match = FORBIDDEN_LLAMACPP_BACKENDS.search(sysinfo)
        if match:
            errors.append(
                f"runner reports non-CPU {match.group(1).lower()} backend in system_info: {sysinfo[:240]}"
            )
    if payload.get("gpu_offload_supported") is not False:
        errors.append(
            "runner reports gpu_offload_supported="
            f"{payload.get('gpu_offload_supported')!r}; CPU-only build required"
        )
    if payload.get("gpu_layers") != 0:
        errors.append(f"runner reports gpu_layers={payload.get('gpu_layers')!r}; expected 0")
    commit = payload.get("llama_cpp_commit")
    if not isinstance(commit, str) or not commit or commit == "unknown":
        errors.append("runner did not report the llama.cpp commit")
    expected_gen = int(cfg.phase_specs[phase]["gen"])
    if payload.get("output_tokens") != expected_gen:
        errors.append(
            f"output_tokens mismatch: runner {payload.get('output_tokens')!r}, expected {expected_gen}"
        )
    generated = payload.get("generated")
    if not isinstance(generated, list) or len(generated) != expected_gen:
        got_gen = len(generated) if isinstance(generated, list) else None
        errors.append(
            f"generated token count mismatch: runner {got_gen!r}, expected {expected_gen}"
        )
    latencies = payload.get("token_latencies_ns")
    expected_lats = max(expected_gen - 1, 0)
    if not isinstance(latencies, list) or len(latencies) != expected_lats:
        got_lats = len(latencies) if isinstance(latencies, list) else None
        errors.append(
            f"token_latencies_ns count mismatch: runner {got_lats!r}, expected {expected_lats}"
        )
    for field in ("model_load_ns", "context_init_ns", "prefill_ns", "ttft_ns"):
        value = payload.get(field)
        if type(value) is not int or value < 0:
            errors.append(f"runner report has invalid {field}: {value!r}")
    return errors


class HostLlamaCppTarget(Target):
    name = "host-llamacpp"

    def __init__(self):
        self._checked = False
        self._binary = None
        self._missing_reason = None

    def _unavailable(self, driver: "Driver", phase: str, reason: str) -> Dict[str, Any]:
        result = driver.null_result(phase, reason)
        result["kind"] = "unavailable"
        result["binary"] = self._binary
        return result

    def _resolve(self, cfg: Config) -> Optional[str]:
        if not self._checked:
            binary = _discover_llamacpp_bin(cfg)
            self._binary = binary
            if not binary or not os.path.isfile(binary):
                self._missing_reason = (
                    "no fixed-token-id llama.cpp runner found at target/llamacpp-tokens "
                    "(run tools/bench/build-llamacpp-tokens.sh or pass --llamacpp-bin)"
                )
            elif not os.access(binary, os.X_OK):
                self._missing_reason = f"llama.cpp runner is not executable: {binary}"
            elif Path(binary).name.startswith("llama-bench"):
                # llama-bench fills prompts with std::rand() % n_vocab; there is
                # no CLI or file option to pass fixed token ids.
                self._missing_reason = (
                    "CPU-only llama-bench synthesizes random prompt tokens and cannot "
                    "receive the canonical fixed prompt token ids; refusing to estimate"
                )
            self._checked = True
        return self._missing_reason

    def measure(self, driver: "Driver", job: Dict[str, Any], common: Dict[str, Any]) -> Dict[str, Any]:
        cfg = driver.cfg
        phase = job["phase"]
        prompt_len = job["prompt_len"]
        repeat = job["repeat"]
        spec = cfg.phase_specs[phase]
        missing_reason = self._resolve(cfg)
        if missing_reason:
            return self._unavailable(driver, phase, missing_reason)

        tokens_path = cfg.out_dir / "prompts" / f"tokens-p{prompt_len}.txt"
        tokens_path.parent.mkdir(parents=True, exist_ok=True)
        tokens_path.write_text(
            " ".join(str(int(tok)) for tok in cfg.prompts[prompt_len]) + "\n",
            encoding="utf-8",
        )
        record_path = cfg.out_dir / "records" / f"host-llamacpp-r{repeat}-{phase}-p{prompt_len}.json"
        record_path.parent.mkdir(parents=True, exist_ok=True)
        cmd = [
            self._binary,
            "--model", str(cfg.model),
            "--tokens-file", str(tokens_path),
            "--context", str(cfg.context_len),
            "--threads", str(cfg.workers),
            "--gen", str(int(spec["gen"])),
            "--warmup", str(int(spec["warmup"])),
        ]
        t0 = time.monotonic()
        try:
            proc = subprocess.run(
                cmd, cwd=str(cfg.root), capture_output=True, text=True, timeout=cfg.timeout,
            )
        except (OSError, subprocess.SubprocessError) as exc:
            result = driver.null_result(phase, f"llamacpp-tokens invocation failed: {exc}")
            result["kind"] = "error"
            result["duration_s"] = round(time.monotonic() - t0, 6)
            result["binary"] = self._binary
            result["command"] = shlex.join(cmd)
            return result
        duration = round(time.monotonic() - t0, 6)
        if proc.returncode != 0:
            detail = (proc.stderr or proc.stdout or "").strip().splitlines()
            short = " | ".join(detail[-3:])[:600] if detail else f"exit {proc.returncode}"
            result = driver.null_result(
                phase, f"llamacpp-tokens failed (exit {proc.returncode}): {short}"
            )
            result["kind"] = "error"
            result["duration_s"] = duration
            result["binary"] = self._binary
            result["command"] = shlex.join(cmd)
            return result
        try:
            payload = json.loads(proc.stdout)
        except json.JSONDecodeError as exc:
            result = driver.null_result(phase, f"llamacpp-tokens produced invalid JSON: {exc}")
            result["kind"] = "error"
            result["duration_s"] = duration
            result["binary"] = self._binary
            result["command"] = shlex.join(cmd)
            return result
        if not isinstance(payload, dict):
            result = driver.null_result(phase, "llamacpp-tokens JSON is not an object")
            result["kind"] = "error"
            result["duration_s"] = duration
            result["binary"] = self._binary
            result["command"] = shlex.join(cmd)
            return result
        record_path.write_text(
            json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        errors = validate_llamacpp_payload(payload, cfg, phase, prompt_len)
        if errors:
            result = driver.null_result(phase, "refused: " + "; ".join(errors))
            result["kind"] = "refused"
            result["duration_s"] = duration
            result["raw_record"] = _rel(cfg.root, record_path)
            result["binary"] = self._binary
            result["command"] = shlex.join(cmd)
            result["evidence"] = evidence_label(
                payload, "smoke" if cfg.smoke else "host-development"
            )
            if isinstance(payload.get("llama_cpp_commit"), str):
                result["llama_cpp_commit"] = payload.get("llama_cpp_commit")
            return result
        pseudo_record = {
            "failure": None,
            "model_load_ns": payload.get("model_load_ns"),
            "engine_init_ns": payload.get("context_init_ns"),
            "runs": [{
                "prefill_ns": payload.get("prefill_ns"),
                "ttft_ns": payload.get("ttft_ns"),
                "token_latencies_ns": payload.get("token_latencies_ns"),
                "generated": payload.get("generated"),
            }],
        }
        metrics, missing = derive_bmllm_metrics(pseudo_record, phase, prompt_len)
        return {
            "kind": "measured",
            "metrics": metrics,
            "missing": missing,
            "duration_s": duration,
            "raw_record": _rel(cfg.root, record_path),
            "target_backend": "llama.cpp-cpu",
            "system_info": payload.get("system_info"),
            "llama_cpp_commit": payload.get("llama_cpp_commit"),
            "llama_cpp_version": payload.get("llama_cpp_version"),
            "batch_size": payload.get("batch_size"),
            "ubatch_size": payload.get("ubatch_size"),
            "kv_type": payload.get("kv_type"),
            "flash_attn_type": payload.get("flash_attn_type"),
            "warmup_runs": payload.get("warmup_runs"),
            "generated": payload.get("generated"),
            "evidence": evidence_label(
                payload, "smoke" if cfg.smoke else "host-development"
            ),
        }


COMMAND_TARGETS = {
    "android-llamacpp": {
        "script": "tools/bench-android-llamacpp.sh",
        "device_bin": "/data/local/tmp/llama-bench",
        "device": True,
    },
    "android-ounpu-cpu": {
        "script": "tools/bench-android-ounpu-cpu.sh",
        "device_bin": "/data/local/tmp/ounpu-bench",
        "device": True,
    },
    "android-ounpu-accelerated": {
        "script": "tools/bench-android-ounpu-accelerated.sh",
        "device_bin": "/data/local/tmp/ounpu-bench",
        "device": True,
    },
    "baremetal-alioth": {
        "script": "tools/bench-baremetal.sh",
        "device": False,
        "extra": ["--target", "alioth", "--variant", "cpu"],
    },
    "baremetal-qemu": {
        "script": "tools/bench-baremetal.sh",
        "device": False,
        "extra": ["--target", "qemu", "--variant", "cpu"],
    },
}


class CommandTarget(Target):
    command_only = True

    def __init__(self, name: str):
        if name not in COMMAND_TARGETS:
            raise DriverError(f"unknown command target: {name}")
        self.name = name
        self.spec = COMMAND_TARGETS[name]

    def build_command(self, driver: "Driver", job: Dict[str, Any]) -> List[str]:
        cfg = driver.cfg
        phase = job["phase"]
        prompt_len = job["prompt_len"]
        repeat = job["repeat"]
        out_path = cfg.out_dir / "planned" / f"{self.name}-r{repeat}-{phase}-p{prompt_len}.json"
        cmd = [
            _rel(cfg.root, cfg.root / self.spec["script"]),
            "--workload", _rel(cfg.root, Path(job["workload_path"])),
        ]
        if self.spec.get("device"):
            cmd += ["--serial", cfg.serial, "--device-bin", self.spec["device_bin"]]
        else:
            cmd += list(self.spec.get("extra", []))
        cmd += ["--out", _rel(cfg.root, out_path)]
        return cmd

    def measure(self, driver: "Driver", job: Dict[str, Any], common: Dict[str, Any]) -> Dict[str, Any]:
        # Command-only targets NEVER call adb, fastboot or any wrapper.
        cmd = self.build_command(driver, job)
        phase = job["phase"]
        result = driver.null_result(
            phase,
            "not executed: command-only target prints exact commands and never calls adb or fastboot",
        )
        result["kind"] = "command_only"
        result["executed"] = False
        result["command"] = shlex.join(cmd)
        result["command_argv"] = cmd
        return result


class Driver:
    def __init__(
        self,
        cfg: Config,
        target_objects: Optional[List[Target]] = None,
        loadavg_fn=None,
    ):
        self.cfg = cfg
        self.target_objects = target_objects
        self.loadavg_fn = loadavg_fn or read_loadavg_default
        self.summary: Dict[str, Any] = {}

    def null_result(self, phase: str, reason: str) -> Dict[str, Any]:
        metrics = {m: None for m in PHASE_METRICS[phase]}
        missing = {m: reason for m in PHASE_METRICS[phase]}
        return {"kind": "unavailable", "metrics": metrics, "missing": missing}

    def _resolve_targets(self) -> List[Target]:
        if self.target_objects is not None:
            return self.target_objects
        out: List[Target] = []
        for name in self.cfg.targets:
            if name == "host-bmllm":
                out.append(HostBmllmTarget())
            elif name == "host-llamacpp":
                out.append(HostLlamaCppTarget())
            elif name in COMMAND_TARGETS:
                out.append(CommandTarget(name))
            else:
                raise DriverError(f"unknown target: {name}")
        return out

    def _base_line(self, repeat: int, target: str, phase: str, prompt_len: int,
                   loadavg: Optional[List[float]]) -> Dict[str, Any]:
        cfg = self.cfg
        return {
            "schema": SCHEMA,
            "kind": None,
            "evidence": "smoke" if cfg.smoke else "host-development",
            "is_result": not cfg.smoke,
            "result_label": SMOKE_LABEL if cfg.smoke else "measurement",
            "repeat": repeat,
            "target": target,
            "phase": phase,
            "prompt_tokens": prompt_len,
            "prompt_sha256": cfg.prompt_sha256[str(prompt_len)],
            "model_sha256": cfg.model_sha256,
            "context_len": cfg.context_len,
            "workers": cfg.workers,
            "output_tokens": cfg.phase_specs[phase]["gen"],
            "commit": cfg.commit,
            "dirty": cfg.dirty,
            "git_note": cfg.git_note or None,
            "loadavg_before": loadavg,
            "load1_before": loadavg[0] if loadavg else None,
            "load_limit": cfg.max_load,
            "started_at": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        }

    def run(self) -> int:
        cfg = self.cfg
        cfg.out_dir.mkdir(parents=True, exist_ok=True)
        targets = self._resolve_targets()
        names = [t.name for t in targets]

        prompts_json = {
            "schema": SCHEMA,
            "model": str(cfg.model),
            "model_sha256": cfg.model_sha256,
            "corpus": str(cfg.corpus),
            "corpus_sha256": cfg.corpus_sha256,
            "prompt_source": cfg.prompt_source,
            "prompts": {str(n): cfg.prompts[n] for n in sorted(cfg.prompts)},
            "prompt_sha256": cfg.prompt_sha256,
            "context_len": cfg.context_len,
            "workers": cfg.workers,
            "phases": {
                ph: {
                    "warmup_runs": cfg.phase_specs[ph]["warmup"],
                    "output_tokens": cfg.phase_specs[ph]["gen"],
                    "load_mode": cfg.phase_specs[ph]["load_mode"],
                }
                for ph in cfg.phases
            },
        }
        (cfg.out_dir / "prompts.json").write_text(
            json.dumps(prompts_json, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )

        workloads: Dict[Tuple[str, int], Path] = {}
        for phase in cfg.phases:
            for n in sorted(cfg.prompts):
                path = cfg.out_dir / "workloads" / f"{phase}-p{n}.toml"
                write_workload(path, cfg, phase, n)
                workloads[(phase, n)] = path

        if cfg.smoke:
            print(f"phase22: {SMOKE_LABEL}")
        print(
            f"phase22: targets={','.join(names)} model_sha256={cfg.model_sha256[:12]} "
            f"prompts={','.join(str(n) for n in sorted(cfg.prompts))} "
            f"context={cfg.context_len} workers={cfg.workers} repeats={cfg.repeats} "
            f"max_load={cfg.max_load:g}"
        )

        raw_path = cfg.out_dir / "raw.jsonl"
        raw_lines: List[Dict[str, Any]] = []
        errors = 0
        with open(raw_path, "w", encoding="utf-8") as raw_fh:
            for repeat in range(1, cfg.repeats + 1):
                order = list(targets) if repeat % 2 == 1 else list(reversed(targets))
                for target in order:
                    if target.command_only and repeat != 1:
                        # Nothing alternates for a command-only target; one exact
                        # command per phase/prompt is enough and keeps output short.
                        continue
                    for phase in cfg.phases:
                        for n in sorted(cfg.prompts):
                            loadavg = self.loadavg_fn()
                            line = self._base_line(repeat, target.name, phase, n, loadavg)
                            job = {
                                "repeat": repeat,
                                "phase": phase,
                                "prompt_len": n,
                                "workload_path": workloads[(phase, n)],
                            }
                            if not target.command_only:
                                if loadavg is None:
                                    res = self.null_result(
                                        phase, "refused: host load average unavailable"
                                    )
                                    res["kind"] = "refused_load"
                                    errors += 1
                                elif loadavg[0] > cfg.max_load:
                                    res = self.null_result(
                                        phase,
                                        f"refused: host 1-minute load average {loadavg[0]:.2f} "
                                        f"exceeds limit {cfg.max_load:g}",
                                    )
                                    res["kind"] = "refused_load"
                                    errors += 1
                                else:
                                    res = target.measure(self, job, line)
                                    if res.get("kind") in ("error", "refused"):
                                        errors += 1
                            else:
                                res = target.measure(self, job, line)
                            # Fill missing reasons for any null metric not explained by target.
                            metrics = res.get("metrics") or {m: None for m in PHASE_METRICS[phase]}
                            missing = dict(res.get("missing") or {})
                            for m in PHASE_METRICS[phase]:
                                if m not in metrics:
                                    metrics[m] = None
                                if metrics[m] is None and m not in missing:
                                    missing[m] = "not measured"
                            line.update(res)
                            line["metrics"] = metrics
                            line["missing"] = missing
                            line["kind"] = res.get("kind") or "unavailable"
                            raw_fh.write(json.dumps(line, separators=(",", ":"), ensure_ascii=False) + "\n")
                            raw_fh.flush()
                            raw_lines.append(line)
                            if target.command_only:
                                print(f"[command only, NOT EXECUTED; no adb/fastboot] {target.name}: {res['command']}")
                            elif line["kind"] == "measured":
                                primary = PHASE_PRIMARY[phase]
                                print(
                                    f"r{repeat} {target.name} {phase} p{n}: "
                                    f"{primary}={metrics.get(primary)} load1={loadavg[0]:.2f}"
                                )
                            else:
                                reason = next(iter(line["missing"].values()), line["kind"])
                                print(f"r{repeat} {target.name} {phase} p{n}: {line['kind']} ({reason[:160]})")

        self.summary = self.build_summary(names, raw_lines)
        self.write_summary(raw_lines)
        return 2 if errors else 0

    def build_summary(self, names: List[str], raw_lines: List[Dict[str, Any]]) -> Dict[str, Any]:
        cfg = self.cfg
        grouped: Dict[Tuple[str, str, int], List[Dict[str, Any]]] = {}
        for line in raw_lines:
            key = (line["target"], line["phase"], int(line["prompt_tokens"]))
            grouped.setdefault(key, []).append(line)

        target_summary: Dict[str, Any] = {}
        for target in names:
            target_summary[target] = {"phases": {}, "command_only": target in COMMAND_TARGETS}
            for phase in cfg.phases:
                target_summary[target]["phases"][phase] = {}
                for n in sorted(cfg.prompts):
                    samples = grouped.get((target, phase, n), [])
                    metrics_out: Dict[str, Any] = {}
                    for metric in PHASE_METRICS[phase]:
                        vals = [
                            float(s["metrics"][metric])
                            for s in samples
                            if s.get("metrics", {}).get(metric) is not None
                        ]
                        stats = metric_stats(vals)
                        if not vals:
                            reasons = sorted({
                                str(s.get("missing", {}).get(metric))
                                for s in samples
                                if s.get("missing", {}).get(metric)
                            })
                            stats["reason"] = "; ".join(reasons) if reasons else "no samples"
                        metrics_out[metric] = stats
                    target_summary[target]["phases"][phase][str(n)] = {
                        "n_samples": len(samples),
                        "raw_kinds": sorted({s.get("kind", "unknown") for s in samples}),
                        "primary_metric": PHASE_PRIMARY[phase],
                        "metrics": metrics_out,
                    }

        # Executable target pairs are compared; command-only targets have no
        # measurements and are listed as NOT EXECUTED in commands.
        executable = [
            t for t in names
            if t not in COMMAND_TARGETS
        ]
        comparisons: List[Dict[str, Any]] = []
        for i, a in enumerate(executable):
            for b in executable[i + 1:]:
                for phase in cfg.phases:
                    metric = PHASE_PRIMARY[phase]
                    for n in sorted(cfg.prompts):
                        sa = target_summary[a]["phases"][phase][str(n)]["metrics"][metric]
                        sb = target_summary[b]["phases"][phase][str(n)]["metrics"][metric]
                        result = compare_ranges(a, sa, b, sb, METRIC_DIRECTIONS[metric])
                        comparisons.append({
                            "target_a": a,
                            "target_b": b,
                            "phase": phase,
                            "prompt_tokens": n,
                            "metric": metric,
                            "result": result,
                            "range_a": [sa["min"], sa["max"]] if sa.get("n") else None,
                            "range_b": [sb["min"], sb["max"]] if sb.get("n") else None,
                            "median_a": sa.get("median"),
                            "median_b": sb.get("median"),
                        })

        commands = [
            {
                "target": line["target"],
                "phase": line["phase"],
                "prompt_tokens": line["prompt_tokens"],
                "repeat": line["repeat"],
                "command": line.get("command"),
                "executed": False,
            }
            for line in raw_lines
            if line.get("kind") == "command_only"
        ]
        raw_evidence = sorted({
            label for label in (
                line.get("evidence") for line in raw_lines
                # Command-only lines carry a placeholder label and measured
                # nothing, so they must not change the summary (review Lh-7).
                if line.get("kind") != "command_only"
            )
            if isinstance(label, str) and label.strip()
        })
        if len(raw_evidence) == 1:
            summary_evidence = raw_evidence[0]
        elif raw_evidence:
            summary_evidence = "+".join(raw_evidence)
        else:
            summary_evidence = "smoke" if cfg.smoke else "host-development"
        return {
            "schema": SCHEMA,
            "evidence": summary_evidence,
            "is_result": not cfg.smoke,
            "result_label": SMOKE_LABEL if cfg.smoke else "measurement",
            "generated_at": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
            "commit": cfg.commit,
            "dirty": cfg.dirty,
            "model": str(cfg.model),
            "model_sha256": cfg.model_sha256,
            "quantization": cfg.quantization,
            "architecture": cfg.architecture,
            "corpus": str(cfg.corpus),
            "corpus_sha256": cfg.corpus_sha256,
            "prompt_source": cfg.prompt_source,
            "prompt_sha256": cfg.prompt_sha256,
            "context_len": cfg.context_len,
            "workers": cfg.workers,
            "gen": cfg.gen,
            "short_burst_gen": cfg.short_burst_gen,
            "repeats": cfg.repeats,
            "max_load": cfg.max_load,
            "targets": names,
            "phases": cfg.phases,
            "prompts": sorted(cfg.prompts),
            "llama_cpp_commits": sorted({
                str(line.get("llama_cpp_commit"))
                for line in raw_lines
                if line.get("llama_cpp_commit")
            }),
            "target_summary": target_summary,
            "comparisons": comparisons,
            "commands": commands,
            "notes": [
                "Ranges are [min, max] over raw repeat samples; faster/slower is "
                "printed only when ranges do not overlap, otherwise within spread.",
                "Missing metrics are null with a reason; nothing is estimated.",
                "Command-only android-* and baremetal-* targets are never executed by this driver and never call adb or fastboot.",
            ],
        }

    def write_summary(self, raw_lines: List[Dict[str, Any]]) -> None:
        cfg = self.cfg
        summary = self.summary
        (cfg.out_dir / "summary.json").write_text(
            json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        lines: List[str] = []
        if cfg.smoke:
            lines.append(SMOKE_LABEL)
        lines += [
            f"commit={cfg.commit} dirty={cfg.dirty}",
            f"model={cfg.model} sha256={cfg.model_sha256}",
            f"context_len={cfg.context_len} workers={cfg.workers} repeats={cfg.repeats} "
            f"max_load={cfg.max_load:g} phases={','.join(cfg.phases)}",
        ]
        for target in summary["targets"]:
            ts = summary["target_summary"][target]
            for phase in cfg.phases:
                for n in sorted(cfg.prompts):
                    entry = ts["phases"][phase][str(n)]
                    metric = entry["primary_metric"]
                    st = entry["metrics"][metric]
                    if st.get("n"):
                        lines.append(
                            f"{target} {phase} p{n}: {metric} median={st['median']:.6g} "
                            f"min={st['min']:.6g} max={st['max']:.6g} spread={st['spread']:.6g} n={st['n']}"
                        )
                    else:
                        lines.append(
                            f"{target} {phase} p{n}: {metric}=null ({st.get('reason', 'missing')})"
                        )
        for comp in summary["comparisons"]:
            lines.append(
                f"compare {comp['target_a']} vs {comp['target_b']} "
                f"{comp['phase']} p{comp['prompt_tokens']} {comp['metric']}: {comp['result']}"
            )
        if summary["commands"]:
            lines.append("command-only targets (NOT EXECUTED; no adb/fastboot):")
            for entry in summary["commands"]:
                lines.append(
                    f"  {entry['target']} {entry['phase']} p{entry['prompt_tokens']}: {entry['command']}"
                )
        text = "\n".join(lines) + "\n"
        (cfg.out_dir / "summary.txt").write_text(text, encoding="utf-8")
        print(f"phase22: wrote {cfg.out_dir / 'raw.jsonl'}, summary.json, summary.txt")
        for line in lines:
            # Keep terminal output short: summary.txt has the full detail.
            if line.startswith(("compare ", "command-only", "  ")):
                print(line)
        if cfg.smoke:
            print(SMOKE_LABEL)


def _parse_int_list(text: str, name: str) -> List[int]:
    try:
        values = [int(p.strip()) for p in text.split(",") if p.strip()]
    except ValueError:
        raise DriverError(f"--{name} must be a comma-separated list of integers")
    if not values or any(v <= 0 for v in values):
        raise DriverError(f"--{name} values must be positive integers")
    if len(set(values)) != len(values):
        raise DriverError(f"--{name} contains duplicates")
    return values


def build_config(args: argparse.Namespace) -> Config:
    root = ROOT
    model = Path(args.model)
    if not model.is_absolute():
        model = root / model
    if not model.is_file():
        raise DriverError(f"model file not found: {model}")
    model_sha = sha256_file(model)
    gguf_info = parse_gguf_info(model)
    quantization = args.quantization or gguf_info["quantization"]
    architecture = gguf_info["architecture"]
    max_seq_len = gguf_info["max_seq_len"]

    prompts = sorted(_parse_int_list(args.prompts, "prompts"))
    phases = [p.strip() for p in args.phases.split(",") if p.strip()]
    bad_phases = [p for p in phases if p not in ALL_PHASES]
    if not phases or bad_phases or len(set(phases)) != len(phases):
        raise DriverError(f"--phases must be a comma-separated subset of {','.join(ALL_PHASES)}")
    targets = [t.strip() for t in args.targets.split(",") if t.strip()]
    if not targets or len(set(targets)) != len(targets):
        raise DriverError("--targets must be a non-empty comma-separated list without duplicates")
    for name in targets:
        if name not in DEFAULT_TARGETS:
            raise DriverError(
                f"unknown target {name!r}; choices are {','.join(DEFAULT_TARGETS)}"
            )

    smoke = bool(args.smoke)
    repeats = args.repeats if args.repeats is not None else (1 if smoke else 5)
    if repeats < 1:
        raise DriverError("--repeats must be >= 1")
    gen = args.gen if args.gen is not None else (4 if smoke else 32)
    short_burst_gen = args.short_burst_gen if args.short_burst_gen is not None else (2 if smoke else 8)
    if gen < 1 or short_burst_gen < 1:
        raise DriverError("--gen and --short-burst-gen must be >= 1")
    context_default = 128 if smoke else 4096
    context_len = args.context if args.context is not None else context_default
    if context_len < 1:
        raise DriverError("--context must be >= 1")
    if args.workers < 1:
        raise DriverError("--workers must be >= 1")
    if args.max_load is None:
        max_load = 4.0
    else:
        max_load = float(args.max_load)
    if max_load <= 0:
        raise DriverError("--max-load must be > 0")
    specs = phase_specs(gen, short_burst_gen)
    max_gen = max(specs[p]["gen"] for p in phases)
    if max(prompts) + max_gen > context_len:
        raise DriverError(
            f"context_len {context_len} is too small for max prompt {max(prompts)} + max gen {max_gen}"
        )
    if max_seq_len is not None and context_len > max_seq_len:
        raise DriverError(
            f"context_len {context_len} exceeds model context length {max_seq_len} in {model}"
        )

    corpus = Path(args.corpus)
    if not corpus.is_absolute():
        corpus = root / corpus
    prompt_info = load_canonical_prompts(
        model, corpus, prompts,
        tokenize_bin=args.tokenize_bin,
        manifest_path=args.prompt_manifest,
    )
    commit, dirty, git_note = git_info(root)
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    if args.out:
        out_dir = Path(args.out)
        if not out_dir.is_absolute():
            out_dir = root / out_dir
    else:
        prefix = "phase22-smoke-" if smoke else "phase22-"
        out_dir = root / "benchmarks" / "results" / "raw" / f"{prefix}{stamp}"
    serial = args.serial or os.environ.get("ANDROID_SERIAL") or "<ANDROID_SERIAL>"
    return Config(
        root=root,
        model=model,
        model_sha256=model_sha,
        quantization=quantization,
        architecture=architecture,
        max_seq_len=max_seq_len,
        corpus=corpus,
        corpus_sha256=prompt_info["corpus_sha256"],
        prompts=prompt_info["prompts"],
        prompt_sha256=prompt_info["prompt_sha256"],
        prompt_source=prompt_info["source"],
        context_len=context_len,
        workers=args.workers,
        gen=gen,
        short_burst_gen=short_burst_gen,
        repeats=repeats,
        max_load=max_load,
        phases=phases,
        phase_specs=specs,
        targets=targets,
        out_dir=out_dir,
        smoke=smoke,
        commit=commit,
        dirty=dirty,
        git_note=git_note,
        llamacpp_bin=args.llamacpp_bin,
        serial=serial,
        timeout=float(args.timeout),
    )


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        prog="tools/bench/phase22.py",
        description="Reproducible Phase 22 benchmark driver (host measurements; command-only android/baremetal targets).",
    )
    p.add_argument("--targets", default=",".join(DEFAULT_TARGETS),
                   help="comma-separated targets (default all; host-bmllm, host-llamacpp, android-*, baremetal-*)")
    p.add_argument("--phases", default=",".join(ALL_PHASES), help="comma-separated phases (default all four)")
    p.add_argument("--prompts", default=",".join(str(n) for n in DEFAULT_PROMPTS),
                   help="comma-separated prompt token counts (default 32,128,512,2048)")
    p.add_argument("--model", default=None, help="GGUF model path (required unless --list-targets)")
    p.add_argument("--corpus", default=str(DEFAULT_CORPUS), help="fixed prompt corpus text")
    p.add_argument("--context", type=int, default=None, help="context length shared by all targets (default 4096; smoke 128)")
    p.add_argument("--workers", type=int, default=4, help="worker count shared by all targets (default 4)")
    p.add_argument("--gen", type=int, default=None, help="sustained phase output tokens (default 32; smoke 4)")
    p.add_argument("--short-burst-gen", type=int, default=None, help="short_burst output tokens (default 8; smoke 2)")
    p.add_argument("--repeats", type=int, default=None, help="alternating repeats per target (default 5; smoke 1)")
    p.add_argument("--max-load", type=float, default=None, help="refuse a run above this 1-minute load average (default 4.0)")
    p.add_argument("--out", default=None, help="output directory (default benchmarks/results/raw/phase22-*)")
    p.add_argument("--smoke", action="store_true", help="mark output SMOKE RUN - NOT A RESULT")
    p.add_argument("--tokenize-bin", default=None, help="llama-tokenize binary/path")
    p.add_argument("--prompt-manifest", default=None, help="precomputed canonical prompt id JSON")
    p.add_argument("--quantization", default=None, help="override GGUF-derived quantization string for workload TOMLs")
    p.add_argument("--llamacpp-bin", default=None, help="CPU-only llama.cpp token runner binary (default: target/llamacpp-tokens)")
    p.add_argument("--serial", default=None, help="Android serial for printed commands only (never calls adb)")
    p.add_argument("--timeout", type=float, default=900.0, help="per-target command timeout seconds (default 900)")
    p.add_argument("--list-targets", action="store_true", help="list targets and exit")
    return p


def main(argv: Optional[List[str]] = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.list_targets:
        for name in DEFAULT_TARGETS:
            kind = "command-only (never calls adb/fastboot)" if name in COMMAND_TARGETS else "executed"
            print(f"{name}: {kind}")
        return 0
    if not args.model:
        parser.error("--model is required")
    try:
        cfg = build_config(args)
        return Driver(cfg).run()
    except DriverError as exc:
        print(f"phase22: error: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
