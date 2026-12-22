#!/usr/bin/env python3
"""Unit tests for tools/bench/phase22.py (python3 standard library only)."""
import json
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import phase22  # noqa: E402


def make_config(tmp: Path, **overrides):
    corpus = tmp / "corpus.txt"
    if not corpus.exists():
        corpus.write_text("fixed benchmark text for unit tests\n", encoding="utf-8")
    prompts = overrides.pop("prompts", {32: list(range(1, 33))})
    if 32 not in prompts:
        prompts = {32: list(range(1, 33)), **prompts}
    model = tmp / "fake.gguf"
    if not model.exists():
        model.write_bytes(b"fake model bytes")
    cfg_kwargs = dict(
        root=phase22.ROOT,
        model=model,
        model_sha256=phase22.sha256_file(model),
        quantization="f32",
        architecture="llama",
        max_seq_len=128,
        corpus=corpus,
        corpus_sha256=phase22.sha256_file(corpus),
        prompts=prompts,
        prompt_sha256={str(n): phase22.prompt_sha256(ids) for n, ids in prompts.items()},
        prompt_source="test-manifest",
        context_len=128,
        workers=1,
        gen=4,
        short_burst_gen=2,
        repeats=1,
        max_load=4.0,
        phases=["cold_start", "warm_start", "short_burst", "sustained"],
        phase_specs=phase22.phase_specs(4, 2),
        targets=["host-bmllm"],
        out_dir=tmp / "out",
        smoke=True,
        commit="deadbeef",
        dirty=False,
        git_note="",
        llamacpp_bin=None,
        serial="<ANDROID_SERIAL>",
        timeout=30.0,
    )
    cfg_kwargs.update(overrides)
    cfg_kwargs["phase_specs"] = phase22.phase_specs(cfg_kwargs["gen"], cfg_kwargs["short_burst_gen"])
    return phase22.Config(**cfg_kwargs)


class FakeTarget(phase22.Target):
    command_only = False

    def __init__(self, name, value_fn):
        self.name = name
        self.value_fn = value_fn
        self.calls = []

    def measure(self, driver, job, common):
        self.calls.append((job["repeat"], job["phase"], job["prompt_len"], job["target"] if "target" in job else self.name))
        phase = job["phase"]
        value = self.value_fn(job)
        metric = phase22.PHASE_PRIMARY[phase]
        metrics = {m: (value if m == metric else None) for m in phase22.PHASE_METRICS[phase]}
        missing = {m: "test leaves secondary metric missing" for m in phase22.PHASE_METRICS[phase] if m != metric}
        if value is None:
            missing[metric] = "target returned no value for test"
        return {"kind": "measured" if value is not None else "unavailable",
                "metrics": metrics, "missing": missing}


def write_fake_llamacpp_runner(tmp: Path, payload, name="llamacpp-tokens", exit_code=0):
    script = tmp / name
    payload_path = tmp / (name + ".payload.json")
    argv_path = tmp / (name + ".argv.json")
    payload_path.write_text(json.dumps(payload), encoding="utf-8")
    script.write_text(
        "#!/usr/bin/env python3\n"
        "import json, sys\n"
        f"open({str(argv_path)!r}, 'w').write(json.dumps(sys.argv))\n"
        f"code = {int(exit_code)}\n"
        "if code != 0:\n"
        "    print('fake runner failure', file=sys.stderr)\n"
        "    sys.exit(code)\n"
        f"print(json.dumps(json.load(open({str(payload_path)!r}))))\n",
        encoding="utf-8",
    )
    script.chmod(script.stat().st_mode | stat.S_IXUSR)
    return script


def make_runner_payload(prompt_ids=None, **overrides):
    if prompt_ids is None:
        prompt_ids = list(range(1, 33))
    gen = int(overrides.get("output_tokens", 4))
    payload = {
        "schema": "phase22-llamacpp-tokens-v1",
        "model_load_ns": 50_000_000,
        "context_init_ns": 10_000_000,
        "prefill_ns": 1_000_000_000,
        "ttft_ns": 1_100_000_000,
        "token_latencies_ns": [10_000_000] * max(gen - 1, 0),
        "generated": [7 + i for i in range(gen)],
        "system_info": "CPU : NEON = 1 | OPENMP = 1",
        "prompt_sha256": phase22.prompt_sha256(prompt_ids),
        "prompt_tokens": len(prompt_ids),
        "context_len": 128,
        "threads": 1,
        "batch_size": 128,
        "ubatch_size": 128,
        "output_tokens": gen,
        "warmup_runs": 1,
        "gpu_layers": 0,
        "gpu_offload_supported": False,
        "llama_cpp_commit": "5f5aa6d05823365c1a1334eec8da508204b94742",
        "llama_cpp_version": "1.1.1-dev",
    }
    payload.update(overrides)
    return payload


def run_host_llamacpp(tmp: Path, payload, **cfg_overrides):
    fake = write_fake_llamacpp_runner(tmp, payload)
    kwargs = dict(phases=["sustained"], llamacpp_bin=str(fake))
    kwargs.update(cfg_overrides)
    cfg = make_config(tmp, **kwargs)
    target = phase22.HostLlamaCppTarget()
    drv = phase22.Driver(cfg, target_objects=[target], loadavg_fn=lambda: [1.0, 1.0, 1.0])
    rc = drv.run()
    raw = json.loads((cfg.out_dir / "raw.jsonl").read_text().splitlines()[0])
    summary = json.loads((cfg.out_dir / "summary.json").read_text())
    return rc, raw, summary, cfg


class PromptTests(unittest.TestCase):
    def test_build_prompt_matches_rust_semantics(self):
        self.assertEqual(phase22.build_prompt([10, 20, 30], None, 8), [10, 20, 30, 10, 20, 30, 10, 20])
        self.assertEqual(phase22.build_prompt([10, 20, 30], 1, 5), [1, 10, 20, 30, 10])
        self.assertEqual(phase22.build_prompt([10, 20, 30], 1, 1), [1])
        self.assertEqual(phase22.build_prompt([10, 20, 30], None, 0), [])

    def test_prompt_sha256_is_little_endian_u32(self):
        import hashlib
        import struct
        expected = hashlib.sha256(struct.pack("<II", 1, 2)).hexdigest()
        self.assertEqual(phase22.prompt_sha256([1, 2]), expected)

    def test_load_canonical_prompts_manifest_checks_corpus_hash_and_lengths(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            corpus = tmp / "corpus.txt"
            corpus.write_text("fixed text", encoding="utf-8")
            model = tmp / "model.gguf"
            model.write_bytes(b"x")
            sha = phase22.sha256_file(corpus)
            manifest = {
                "corpus_sha256": sha,
                "prompts": {str(n): list(range(n)) for n in (32, 128, 512, 2048)},
            }
            mp = tmp / "manifest.json"
            mp.write_text(json.dumps(manifest), encoding="utf-8")
            info = phase22.load_canonical_prompts(
                model, corpus, [32, 128, 512, 2048], manifest_path=str(mp)
            )
            for n in (32, 128, 512, 2048):
                self.assertEqual(len(info["prompts"][n]), n)
                self.assertEqual(info["prompt_sha256"][str(n)], phase22.prompt_sha256(list(range(n))))
            manifest["corpus_sha256"] = "0" * 64
            mp.write_text(json.dumps(manifest), encoding="utf-8")
            with self.assertRaises(phase22.DriverError):
                phase22.load_canonical_prompts(model, corpus, [32], manifest_path=str(mp))
            manifest["corpus_sha256"] = sha
            manifest["prompts"]["32"] = [1, 2]
            mp.write_text(json.dumps(manifest), encoding="utf-8")
            with self.assertRaises(phase22.DriverError):
                phase22.load_canonical_prompts(model, corpus, [32], manifest_path=str(mp))

    def test_load_canonical_prompts_from_fake_tokenize_is_deterministic(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            corpus = tmp / "corpus.txt"
            corpus.write_text("fixed text", encoding="utf-8")
            model = tmp / "model.gguf"
            model.write_bytes(b"x")
            fake = tmp / "fake-tokenize.py"
            fake.write_text(
                "#!/usr/bin/env python3\n"
                "import json, sys\n"
                "if '--no-bos' in sys.argv:\n"
                "    print(json.dumps([10, 20, 30, 40]))\n"
                "else:\n"
                "    print(json.dumps([1, 10, 20, 30, 40]))\n",
                encoding="utf-8",
            )
            fake.chmod(fake.stat().st_mode | stat.S_IXUSR)
            info1 = phase22.load_canonical_prompts(
                model, corpus, [32, 128, 512, 2048], tokenize_bin=str(fake)
            )
            info2 = phase22.load_canonical_prompts(
                model, corpus, [32, 128, 512, 2048], tokenize_bin=str(fake)
            )
            self.assertEqual(info1["bos"], 1)
            self.assertEqual(info1["cycle"], [10, 20, 30, 40])
            self.assertEqual(info1["prompts"], info2["prompts"])
            for n in (32, 128, 512, 2048):
                self.assertEqual(len(info1["prompts"][n]), n)
                self.assertEqual(info1["prompts"][n][0], 1)
                self.assertEqual(info1["prompts"][n][1:5], [10, 20, 30, 40])


class MetricsTests(unittest.TestCase):
    def test_derive_bmllm_metrics_and_missing_reasons(self):
        record = {
            "failure": None,
            "model_load_ns": 50_000_000,
            "engine_init_ns": 10_000_000,
            "runs": [{
                "prefill_ns": 1_000_000_000,
                "ttft_ns": 1_100_000_000,
                "token_latencies_ns": [10_000_000, 10_000_000, 10_000_000],
                "generated": [1, 2, 3, 4],
            }],
        }
        m, missing = phase22.derive_bmllm_metrics(record, "cold_start", 128)
        self.assertAlmostEqual(m["startup_ms"], 1160.0)
        self.assertAlmostEqual(m["model_load_ms"], 50.0)
        self.assertAlmostEqual(m["engine_init_ms"], 10.0)
        self.assertAlmostEqual(m["ttft_ms"], 1100.0)
        self.assertAlmostEqual(m["prefill_tok_s"], 128.0)
        self.assertEqual(missing, {})

        m, _ = phase22.derive_bmllm_metrics(record, "warm_start", 128)
        self.assertAlmostEqual(m["warm_start_ms"], 1100.0)

        m, _ = phase22.derive_bmllm_metrics(record, "short_burst", 128)
        self.assertAlmostEqual(m["short_burst_tok_s"], 4 * 1e9 / 1_130_000_000)
        self.assertAlmostEqual(m["decode_tok_s"], 100.0)

        m, _ = phase22.derive_bmllm_metrics(record, "sustained", 128)
        self.assertAlmostEqual(m["sustained_tok_s"], 100.0)

        single = {
            "failure": None, "model_load_ns": 1, "engine_init_ns": 1,
            "runs": [{"prefill_ns": 10, "ttft_ns": 12, "token_latencies_ns": [], "generated": [7]}],
        }
        m, missing = phase22.derive_bmllm_metrics(single, "sustained", 32)
        self.assertIsNone(m["decode_tok_s"])
        self.assertIn("no decode token latencies", missing["decode_tok_s"])
        self.assertIsNone(m["sustained_tok_s"])
        self.assertIn("decode", missing["sustained_tok_s"])

        failed = dict(record, failure="cancelled")
        m, missing = phase22.derive_bmllm_metrics(failed, "cold_start", 128)
        self.assertTrue(all(v is None for v in m.values()))
        self.assertTrue(all("target failure: cancelled" == r for r in missing.values()))

    def test_validate_record_identity_rejects_model_and_prompt_mismatch(self):
        prompt = list(range(32))
        record = {
            "model_sha256": "a" * 64,
            "prompt_sha256": phase22.prompt_sha256(prompt),
            "config": {
                "prompt_tokens": prompt,
                "context_len": 128,
                "workers": 4,
                "output_tokens": 8,
            },
        }
        self.assertEqual(
            phase22.validate_record_identity(record, "a" * 64, prompt, 128, 4, 8), []
        )
        self.assertTrue(
            any("model_sha256 mismatch" in e
                for e in phase22.validate_record_identity(record, "b" * 64, prompt, 128, 4, 8))
        )
        bad_prompt = list(prompt)
        bad_prompt[5] = 999
        self.assertTrue(
            any("prompt token ids differ" in e
                for e in phase22.validate_record_identity(record, "a" * 64, bad_prompt, 128, 4, 8))
        )
        self.assertTrue(
            any("context_len mismatch" in e
                for e in phase22.validate_record_identity(record, "a" * 64, prompt, 4096, 4, 8))
        )
        self.assertTrue(
            any("workers mismatch" in e
                for e in phase22.validate_record_identity(record, "a" * 64, prompt, 128, 1, 8))
        )

    def test_metric_stats(self):
        s = phase22.metric_stats([1.0, 4.0, 2.0])
        self.assertEqual(s, {"n": 3, "median": 2.0, "min": 1.0, "max": 4.0, "spread": 3.0})
        self.assertEqual(
            phase22.metric_stats([]),
            {"n": 0, "median": None, "min": None, "max": None, "spread": None},
        )

    def test_compare_ranges_only_calls_faster_or_slower_outside_ranges(self):
        def stats(vals):
            d = phase22.metric_stats(vals)
            if not vals:
                d["reason"] = "missing test value"
            return d

        self.assertEqual(
            phase22.compare_ranges("a", stats([1, 2, 3]), "b", stats([2, 3, 4]), True),
            "within spread",
        )
        self.assertEqual(
            phase22.compare_ranges("a", stats([1, 1.5, 2]), "b", stats([3, 3.5, 4]), True),
            "a slower than b",
        )
        self.assertEqual(
            phase22.compare_ranges("a", stats([5, 5.5, 6]), "b", stats([3, 3.5, 4]), True),
            "a faster than b",
        )
        self.assertEqual(
            phase22.compare_ranges("a", stats([1, 1.5, 2]), "b", stats([3, 3.5, 4]), False),
            "a faster than b",
        )
        result = phase22.compare_ranges("a", stats([]), "b", stats([3, 3.5, 4]), True)
        self.assertTrue(result.startswith("not compared: missing metric"))
        self.assertIn("a: missing test value", result)


class DriverTests(unittest.TestCase):
    def test_compare_ranges_needs_three_runs_each(self):
        few, enough = phase22.metric_stats([1.0, 1.1]), phase22.metric_stats([5.0, 5.1, 5.2])
        for a, b in ((few, enough), (enough, few)):
            self.assertIn("not compared", phase22.compare_ranges("a", a, "b", b, True))

    def test_alternating_order_raw_jsonl_summary_and_comparison(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            cfg = make_config(
                tmp,
                phases=["short_burst"],
                prompts={32: list(range(1, 33))},
                repeats=3,
                smoke=False,
            )
            values = {
                "fake-a": {1: 10.0, 2: 12.0, 3: 11.0},
                "fake-b": {1: 20.0, 2: 22.0, 3: 21.0},
            }
            targets = [
                FakeTarget("fake-a", lambda job: values["fake-a"][job["repeat"]]),
                FakeTarget("fake-b", lambda job: values["fake-b"][job["repeat"]]),
            ]
            drv = phase22.Driver(cfg, target_objects=targets, loadavg_fn=lambda: [1.25, 1.0, 0.75])
            rc = drv.run()
            self.assertEqual(rc, 0)
            raw = [json.loads(line) for line in (cfg.out_dir / "raw.jsonl").read_text().splitlines()]
            self.assertEqual(len(raw), 6)
            self.assertEqual(
                [(r["repeat"], r["target"]) for r in raw],
                [(1, "fake-a"), (1, "fake-b"), (2, "fake-b"), (2, "fake-a"),
                 (3, "fake-a"), (3, "fake-b")],
            )
            for r in raw:
                self.assertEqual(r["commit"], "deadbeef")
                self.assertIs(r["dirty"], False)
                self.assertEqual(r["loadavg_before"], [1.25, 1.0, 0.75])
                self.assertEqual(r["model_sha256"], cfg.model_sha256)
                self.assertEqual(r["prompt_sha256"], cfg.prompt_sha256["32"])
                self.assertIs(r["is_result"], True)
            summary = json.loads((cfg.out_dir / "summary.json").read_text())
            stats_a = summary["target_summary"]["fake-a"]["phases"]["short_burst"]["32"]["metrics"]["short_burst_tok_s"]
            stats_b = summary["target_summary"]["fake-b"]["phases"]["short_burst"]["32"]["metrics"]["short_burst_tok_s"]
            self.assertEqual(stats_a, {"n": 3, "median": 11.0, "min": 10.0, "max": 12.0, "spread": 2.0})
            self.assertEqual(stats_b, {"n": 3, "median": 21.0, "min": 20.0, "max": 22.0, "spread": 2.0})
            comp = summary["comparisons"][0]
            self.assertEqual(comp["result"], "fake-a slower than fake-b")
            self.assertIn("fake-a slower than fake-b", (cfg.out_dir / "summary.txt").read_text())

    def test_overlapping_ranges_print_within_spread(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            cfg = make_config(tmp, phases=["short_burst"], repeats=3, smoke=False)
            targets = [
                FakeTarget("fake-a", lambda job: 10.0 if job["repeat"] == 1 else 30.0),
                FakeTarget("fake-b", lambda job: 15.0 if job["repeat"] == 1 else 20.0),
            ]
            drv = phase22.Driver(cfg, target_objects=targets, loadavg_fn=lambda: [1.0, 1.0, 1.0])
            self.assertEqual(drv.run(), 0)
            summary = json.loads((cfg.out_dir / "summary.json").read_text())
            self.assertEqual(summary["comparisons"][0]["result"], "within spread")
            self.assertIn("within spread", (cfg.out_dir / "summary.txt").read_text())

    def test_load_average_above_limit_refuses_without_running(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            cfg = make_config(tmp, phases=["short_burst"], repeats=1, max_load=2.0)
            called = []
            target = FakeTarget("fake-a", lambda job: called.append(job) or 1.0)
            drv = phase22.Driver(cfg, target_objects=[target], loadavg_fn=lambda: [9.5, 2.0, 1.0])
            self.assertEqual(drv.run(), 2)
            self.assertEqual(called, [])
            raw = json.loads((cfg.out_dir / "raw.jsonl").read_text().splitlines()[0])
            self.assertEqual(raw["kind"], "refused_load")
            self.assertEqual(raw["loadavg_before"], [9.5, 2.0, 1.0])
            self.assertTrue(all(v is None for v in raw["metrics"].values()))
            self.assertIn("exceeds limit 2", raw["missing"]["short_burst_tok_s"])
            summary = json.loads((cfg.out_dir / "summary.json").read_text())
            st = summary["target_summary"]["fake-a"]["phases"]["short_burst"]["32"]["metrics"]["short_burst_tok_s"]
            self.assertEqual(st["n"], 0)
            self.assertIn("exceeds limit 2", st["reason"])

    def test_smoke_label_and_null_metric_reason(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            cfg = make_config(tmp, phases=["short_burst"], repeats=1, smoke=True)
            target = FakeTarget("fake-a", lambda job: None)
            drv = phase22.Driver(cfg, target_objects=[target], loadavg_fn=lambda: [0.5, 0.5, 0.5])
            self.assertEqual(drv.run(), 0)
            raw = json.loads((cfg.out_dir / "raw.jsonl").read_text().splitlines()[0])
            self.assertEqual(raw["evidence"], "smoke")
            self.assertIs(raw["is_result"], False)
            self.assertIn("SMOKE RUN", raw["result_label"])
            self.assertIsNone(raw["metrics"]["short_burst_tok_s"])
            self.assertIn("no value", raw["missing"]["short_burst_tok_s"])
            summary = json.loads((cfg.out_dir / "summary.json").read_text())
            self.assertIs(summary["is_result"], False)
            self.assertTrue((cfg.out_dir / "summary.txt").read_text().startswith("SMOKE RUN"))

    def test_host_llamacpp_refuses_llama_bench_without_fixed_token_ids(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            fake_bench = tmp / "llama-bench"
            fake_bench.write_text("#!/bin/sh\necho 'Available devices:'\necho '  (none)'\n", encoding="utf-8")
            fake_bench.chmod(fake_bench.stat().st_mode | stat.S_IXUSR)
            cfg = make_config(tmp, phases=["short_burst"], llamacpp_bin=str(fake_bench))
            target = phase22.HostLlamaCppTarget()
            drv = phase22.Driver(cfg, target_objects=[target], loadavg_fn=lambda: [1.0, 1.0, 1.0])
            self.assertEqual(drv.run(), 0)
            raw = json.loads((cfg.out_dir / "raw.jsonl").read_text().splitlines()[0])
            self.assertEqual(raw["kind"], "unavailable")
            self.assertIsNone(raw["metrics"]["short_burst_tok_s"])
            self.assertIn("cannot receive the canonical fixed prompt token ids",
                          raw["missing"]["short_burst_tok_s"])

    def test_host_llamacpp_measures_records_commit_batch_and_echoed_settings(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            payload = make_runner_payload()
            rc, raw, summary, cfg = run_host_llamacpp(tmp, payload)
            self.assertEqual(rc, 0)
            self.assertEqual(raw["kind"], "measured")
            self.assertEqual(raw["llama_cpp_commit"], payload["llama_cpp_commit"])
            self.assertEqual(raw["llama_cpp_version"], payload["llama_cpp_version"])
            self.assertEqual(raw["batch_size"], 128)
            self.assertEqual(raw["ubatch_size"], 128)
            self.assertEqual(raw["system_info"], payload["system_info"])
            self.assertEqual(raw["generated"], payload["generated"])
            self.assertAlmostEqual(raw["metrics"]["sustained_tok_s"], 100.0)
            self.assertAlmostEqual(raw["metrics"]["prefill_tok_s"], 32.0)
            self.assertAlmostEqual(raw["metrics"]["ttft_ms"], 1100.0)
            self.assertEqual(summary["llama_cpp_commits"], [payload["llama_cpp_commit"]])
            argv = json.loads((tmp / "llamacpp-tokens.argv.json").read_text())
            self.assertEqual(argv[argv.index("--model") + 1], str(cfg.model))
            self.assertEqual(argv[argv.index("--context") + 1], "128")
            self.assertEqual(argv[argv.index("--threads") + 1], "1")
            self.assertEqual(argv[argv.index("--gen") + 1], "4")
            self.assertEqual(argv[argv.index("--warmup") + 1], "1")
            tokens_file = Path(argv[argv.index("--tokens-file") + 1])
            self.assertEqual(
                tokens_file.read_text().split(), [str(i) for i in range(1, 33)]
            )
            raw_record = json.loads(Path(raw["raw_record"]).read_text())
            self.assertEqual(raw_record, payload)

    def test_host_llamacpp_refuses_each_echo_or_backend_mismatch(self):
        cases = [
            ("prompt hash mismatch", {"prompt_sha256": "0" * 64}, "prompt_sha256 mismatch"),
            ("context mismatch", {"context_len": 64}, "context_len mismatch"),
            ("threads mismatch", {"threads": 4}, "threads mismatch"),
            ("metal backend", {"system_info": "Metal : GPU = 1"}, "non-CPU metal backend"),
            ("cuda backend", {"system_info": "CUDA : GPU = 1"}, "non-CPU cuda backend"),
            ("blas backend", {"system_info": "CPU : BLAS = 1"}, "non-CPU blas backend"),
            ("gpu offload", {"gpu_offload_supported": True}, "gpu_offload_supported=True"),
            ("missing commit", {"llama_cpp_commit": ""}, "did not report the llama.cpp commit"),
        ]
        for name, override, expected in cases:
            with self.subTest(name=name), tempfile.TemporaryDirectory() as td:
                payload = make_runner_payload(**override)
                rc, raw, summary, _ = run_host_llamacpp(Path(td), payload)
                self.assertEqual(rc, 2)
                self.assertEqual(raw["kind"], "refused")
                self.assertIsNone(raw["metrics"]["sustained_tok_s"])
                reason = raw["missing"]["sustained_tok_s"]
                self.assertIn("refused:", reason)
                self.assertIn(expected, reason)
                expected_commits = [payload["llama_cpp_commit"]] if payload["llama_cpp_commit"] else []
                self.assertEqual(summary["llama_cpp_commits"], expected_commits)

    def test_host_llamacpp_unavailable_without_runner(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            missing = str(tmp / "missing-llamacpp-tokens")
            cfg = make_config(tmp, phases=["sustained"], llamacpp_bin=missing)
            target = phase22.HostLlamaCppTarget()
            drv = phase22.Driver(cfg, target_objects=[target], loadavg_fn=lambda: [1.0, 1.0, 1.0])
            self.assertEqual(drv.run(), 0)
            raw = json.loads((cfg.out_dir / "raw.jsonl").read_text().splitlines()[0])
            self.assertEqual(raw["kind"], "unavailable")
            self.assertEqual(raw["binary"], missing)
            self.assertIn("build-llamacpp-tokens.sh", raw["missing"]["sustained_tok_s"])

    def test_host_bmllm_inherits_evidence_label_from_record(self):
        for record_evidence, expected in (
            ("physical-device", "physical-device"),
            ("emulated", "emulated"),
            (None, "host-development"),
        ):
            with self.subTest(record_evidence=record_evidence), tempfile.TemporaryDirectory() as td:
                tmp = Path(td)
                cfg = make_config(
                    tmp, phases=["sustained"], repeats=1, smoke=False,
                )
                prompt_ids = list(range(1, 33))
                record = {
                    "failure": None,
                    "model_sha256": cfg.model_sha256,
                    "prompt_sha256": phase22.prompt_sha256(prompt_ids),
                    "config": {
                        "prompt_tokens": prompt_ids,
                        "context_len": cfg.context_len,
                        "workers": cfg.workers,
                        "output_tokens": cfg.gen,
                    },
                    "model_load_ns": 50_000_000,
                    "engine_init_ns": 10_000_000,
                    "runs": [{
                        "prefill_ns": 1_000_000_000,
                        "ttft_ns": 1_100_000_000,
                        "token_latencies_ns": [10_000_000] * (cfg.gen - 1),
                        "generated": [7] * cfg.gen,
                    }],
                }
                if record_evidence is not None:
                    record["evidence"] = record_evidence

                def fake_run(cmd, **kwargs):
                    out = Path(cmd[cmd.index("--out") + 1])
                    out.parent.mkdir(parents=True, exist_ok=True)
                    out.write_text(json.dumps(record), encoding="utf-8")
                    return subprocess.CompletedProcess(cmd, 0, stdout="", stderr="")

                target = phase22.HostBmllmTarget()
                drv = phase22.Driver(
                    cfg, target_objects=[target], loadavg_fn=lambda: [1.0, 1.0, 1.0]
                )
                with mock.patch.object(phase22.subprocess, "run", side_effect=fake_run):
                    self.assertEqual(drv.run(), 0)
                raw = json.loads((cfg.out_dir / "raw.jsonl").read_text().splitlines()[0])
                self.assertEqual(raw["kind"], "measured")
                self.assertEqual(raw["evidence"], expected)
                self.assertEqual(raw["evidence_level"], record_evidence)
                summary = json.loads((cfg.out_dir / "summary.json").read_text())
                self.assertEqual(summary["evidence"], expected)

    def _host_record(self, cfg, evidence):
        prompt_ids = list(range(1, 33))
        record = {
            "failure": None,
            "model_sha256": cfg.model_sha256,
            "prompt_sha256": phase22.prompt_sha256(prompt_ids),
            "config": {
                "prompt_tokens": prompt_ids,
                "context_len": cfg.context_len,
                "workers": cfg.workers,
                "output_tokens": cfg.gen,
            },
            "model_load_ns": 50_000_000,
            "engine_init_ns": 10_000_000,
            "runs": [{
                "prefill_ns": 1_000_000_000,
                "ttft_ns": 1_100_000_000,
                "token_latencies_ns": [10_000_000] * (cfg.gen - 1),
                "generated": [7] * cfg.gen,
            }],
            "evidence": evidence,
        }

        def fake_run(cmd, **kwargs):
            out = Path(cmd[cmd.index("--out") + 1])
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_text(json.dumps(record), encoding="utf-8")
            return subprocess.CompletedProcess(cmd, 0, stdout="", stderr="")
        return fake_run

    def test_command_only_lines_do_not_change_summary_evidence(self):
        # Review Lh-7: a physical-device host record plus a command-only
        # target must still summarise as physical-device.
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            cfg = make_config(
                tmp, phases=["sustained"], repeats=1, smoke=False,
                targets=["host-bmllm", "android-llamacpp"],
            )
            drv = phase22.Driver(
                cfg,
                target_objects=[phase22.HostBmllmTarget(), phase22.CommandTarget("android-llamacpp")],
                loadavg_fn=lambda: [1.0, 1.0, 1.0],
            )
            with mock.patch.object(phase22.subprocess, "run",
                                   side_effect=self._host_record(cfg, "physical-device")):
                self.assertEqual(drv.run(), 0)
            summary = json.loads((cfg.out_dir / "summary.json").read_text())
            self.assertEqual(summary["evidence"], "physical-device")

    def test_unknown_evidence_label_is_refused(self):
        # Review Lh-8.
        self.assertEqual(phase22.evidence_label({"evidence": " emulated "}, "x"), "emulated")
        self.assertEqual(phase22.evidence_label({}, "host-development"), "host-development")
        with self.assertRaises(phase22.DriverError):
            phase22.evidence_label({"evidence": "bogus"}, "host-development")

    def test_command_only_targets_print_commands_and_never_call_adb_fastboot(self):
        for target_name in ("android-llamacpp", "baremetal-alioth"):
            with tempfile.TemporaryDirectory() as td:
                tmp = Path(td)
                cfg = make_config(
                    tmp, phases=["cold_start"], prompts={32: list(range(1, 33))},
                    targets=[target_name], repeats=1,
                )
                target = phase22.CommandTarget(target_name)
                drv = phase22.Driver(cfg, target_objects=[target], loadavg_fn=lambda: [1.0, 1.0, 1.0])
                with mock.patch.object(phase22.subprocess, "run", side_effect=AssertionError("subprocess.run called")), \
                        mock.patch.object(phase22.subprocess, "check_output", side_effect=AssertionError("check_output called")):
                    self.assertEqual(drv.run(), 0)
                raw = json.loads((cfg.out_dir / "raw.jsonl").read_text().splitlines()[0])
                self.assertEqual(raw["kind"], "command_only")
                self.assertIs(raw["executed"], False)
                self.assertIn("tools/bench-", raw["command"])
                self.assertTrue(all(v is None for v in raw["metrics"].values()))
                self.assertIn("never calls adb or fastboot", raw["missing"]["startup_ms"])
                self.assertNotIn("adb ", raw["command"])
                self.assertNotIn("fastboot ", raw["command"])
                summary = json.loads((cfg.out_dir / "summary.json").read_text())
                self.assertEqual(len(summary["commands"]), 1)
                self.assertIs(summary["commands"][0]["executed"], False)


if __name__ == "__main__":
    unittest.main()
