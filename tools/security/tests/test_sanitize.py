#!/usr/bin/env python3
"""Tests for the privacy sanitizer and scan-repo project rules.

All fixture serials, user names and paths are assembled at runtime so no real
or realistic device/person value is committed to the repository.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


THIS_DIR = Path(__file__).resolve().parent
SECURITY_DIR = THIS_DIR.parent
REPO_ROOT = SECURITY_DIR.parents[1]
SANITIZER = SECURITY_DIR / "sanitize-evidence.py"
SCAN_SCRIPT = SECURITY_DIR / "scan-repo.sh"
SCAN_RULES = SECURITY_DIR / "scan_rules.py"


def load_module():
    import importlib.util

    spec = importlib.util.spec_from_file_location("sanitize_evidence", str(SANITIZER))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def run_sanitizer(*args, cwd=None):
    return subprocess.run(
        [sys.executable, str(SANITIZER)] + [str(a) for a in args],
        cwd=str(cwd) if cwd else None,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        universal_newlines=True,
    )


class SanitizerTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="p23-sanitize-"))
        self.repo = self.tmp / "repo"
        (self.repo / "benchmarks").mkdir(parents=True)
        (self.repo / "docs").mkdir(parents=True)
        self.serial = "0123" + "abcd"
        self.serial2 = "f00d" + "cafe"
        self.user = "fixtureuser"

    def tearDown(self):
        shutil.rmtree(str(self.tmp), ignore_errors=True)

    def write(self, rel, content):
        path = self.repo / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(content, bytes):
            path.write_bytes(content)
        else:
            path.write_text(content, encoding="utf-8")
        return path

    def sanitize_all(self, *extra):
        return run_sanitizer(
            "--repo-root", self.repo, *extra, self.repo, cwd=self.tmp
        )

    def test_serial_aliasing_is_stable_and_wireless_names_use_alias(self):
        serial = self.serial
        serial2 = self.serial2
        self.write(
            "a.json",
            json.dumps({
                "adb_serial": serial,
                "wireless": "adb-" + serial + "-r6VC2t._adb-tls-connect._tcp",
                "keep": "value",
            }),
        )
        self.write(
            "docs/notes.txt",
            "\n".join([
                "adb" + " -s " + serial,
                "ANDROID_" + "SERIAL=" + serial,
                "ro." + "serialno=" + serial,
                "adb: device '" + serial + "' not found",
                "adb-" + serial + "-r6VC2t._adb-tls-connect._tcp",
                "adb" + " -s adb-" + serial
                + "-r6VC2t._adb-tls-connect._tcp shell true",
                "plain " + serial + " token",
            ]) + "\n",
        )
        self.write(
            "docs/second.txt",
            "fast" + "boot -s " + serial2 + "\n",
        )
        before = sorted(p.relative_to(self.repo).as_posix()
                        for p in self.repo.rglob("*") if p.is_file())
        result = self.sanitize_all()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn(serial, result.stdout + result.stderr)
        self.assertNotIn(serial2, result.stdout + result.stderr)
        self.assertNotIn(self.user, result.stdout + result.stderr)

        first = (self.repo / "a.json").read_text(encoding="utf-8")
        data = json.loads(first)
        self.assertEqual(data["adb_serial"], "device-A")
        self.assertEqual(
            data["wireless"],
            "adb-device-A-r6VC2t._adb-tls-connect._tcp",
        )
        notes = (self.repo / "docs/notes.txt").read_text(encoding="utf-8")
        self.assertNotIn(serial, notes)
        self.assertEqual(notes.count("device-A"), 7)
        self.assertNotIn("device-B", notes)
        self.assertIn(
            "adb -s adb-device-A-r6VC2t._adb-tls-connect._tcp shell true",
            notes,
        )
        self.assertIn("plain device-A token", notes)
        second = (self.repo / "docs/second.txt").read_text(encoding="utf-8")
        self.assertEqual(second.strip(), "fastboot -s device-B")
        after = sorted(p.relative_to(self.repo).as_posix()
                       for p in self.repo.rglob("*") if p.is_file())
        self.assertEqual(before, after, "sanitizer must not write a mapping file")

    def test_numbers_hashes_token_ids_and_timing_unchanged(self):
        serial = self.serial
        commit = ("a" * 12) + serial + ("b" * 20)
        sha256 = ("c" * 20) + serial + ("d" * 36)
        self.assertEqual(len(commit), 40)
        self.assertEqual(len(sha256), 64)
        original = "\n".join([
            "adb" + " -s " + serial,
            "commit " + commit,
            "sha256 " + sha256,
            "eleven " + "12345678901",
            "timing 12.345 ms",
            "token_id tok-9f8e7d6c",
            "count 987654321",
        ]) + "\n"
        self.write("docs/values.txt", original)
        result = self.sanitize_all()
        self.assertEqual(result.returncode, 0, result.stderr)
        after = (self.repo / "docs/values.txt").read_text(encoding="utf-8")
        self.assertIn("adb -s device-A", after)
        for unchanged in (
            "commit " + commit,
            "sha256 " + sha256,
            "eleven 12345678901",
            "timing 12.345 ms",
            "token_id tok-9f8e7d6c",
            "count 987654321",
        ):
            self.assertIn(unchanged, after)

    def test_json_stays_valid_and_equal_except_sanitized_fields(self):
        serial = self.serial
        user = self.user
        inside = "/Us" + "ers/" + user + "/repo/benchmarks/data.json"
        outside = "/Us" + "ers/" + user + "/Android/sdk/ndk/props"
        tmp_path = "/private/tmp/" + "claude-" + "501/s/123/scratch/f.txt"
        original = {
            "adb_serial": serial,
            "serial": serial,
            "wireless": "adb-" + serial + "-r6VC2t._adb-tls-connect._tcp",
            "inside": inside,
            "outside": outside,
            "tmp": tmp_path,
            "number": 123456789012345,
            "commit": "e" * 40,
            "sha256": "f" * 64,
            "timing_ms": 123.456,
            "token_id": "tok-abc123",
            "nested": {
                "list": [1, 2.5, "keep"],
                "equal": "value",
            },
        }
        path = self.repo / "benchmarks/data.json"
        path.write_text(json.dumps(original, indent=2) + "\n", encoding="utf-8")
        result = self.sanitize_all()
        self.assertEqual(result.returncode, 0, result.stderr)
        after = json.loads(path.read_text(encoding="utf-8"))
        expected = json.loads(json.dumps(original))
        expected["adb_serial"] = "device-A"
        expected["serial"] = "device-A"
        expected["wireless"] = "adb-device-A-r6VC2t._adb-tls-connect._tcp"
        expected["inside"] = "$REPO/benchmarks/data.json"
        expected["outside"] = "$HOME/Android/sdk/ndk/props"
        expected["tmp"] = "$SCRATCH/f.txt"
        self.assertEqual(after, expected)

    def test_idempotent_and_check_mode_reports_without_writing(self):
        serial = self.serial
        self.write(
            "docs/check.txt",
            "adb" + " -s " + serial + "\n"
            + "/Us" + "ers/" + self.user + "/notes/x.txt\n",
        )
        path = self.repo / "docs/check.txt"
        original = path.read_bytes()
        check = self.sanitize_all("--check")
        self.assertEqual(check.returncode, 1)
        self.assertEqual(path.read_bytes(), original)
        self.assertIn("would-sanitize", check.stdout)
        self.assertNotIn(serial, check.stdout + check.stderr)
        first = self.sanitize_all()
        self.assertEqual(first.returncode, 0, first.stderr)
        snapshot = path.read_bytes()
        second = self.sanitize_all()
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(path.read_bytes(), snapshot)
        self.assertEqual(second.stdout.strip(), "")
        clean = self.sanitize_all("--check")
        self.assertEqual(clean.returncode, 0)
        self.assertEqual(clean.stdout.strip(), "")

    def test_paths_inside_and_outside_repo(self):
        user = self.user
        inside = "/Us" + "ers/" + user + "/repo/benchmarks/log.txt"
        outside = "/Us" + "ers/" + user + "/Desktop/notes/a.txt"
        home = "/home/" + user + "/work/file.txt"
        tmp_path = "/private/tmp/" + "claude-" + "501/s/9/scratch/out.log"
        rel_tmp = "../../../../../private/tmp/" + "claude-" + "501/s/9/scratch/out.log"
        win = "C:" + chr(92) + "Users" + chr(92) + user + chr(92) + "Docs" + chr(92) + "a.txt"
        self.write(
            "benchmarks/log.txt",
            "\n".join([
                "inside " + inside,
                "outside " + outside,
                "home " + home,
                "tmp " + tmp_path,
                "reltmp " + rel_tmp,
                "win " + win,
            ]) + "\n",
        )
        result = self.sanitize_all()
        self.assertEqual(result.returncode, 0, result.stderr)
        text = (self.repo / "benchmarks/log.txt").read_text(encoding="utf-8")
        self.assertIn("inside $REPO/benchmarks/log.txt", text)
        self.assertIn("outside $HOME/Desktop/notes/a.txt", text)
        self.assertIn("home $HOME/work/file.txt", text)
        self.assertIn("tmp $SCRATCH/out.log", text)
        self.assertIn("reltmp $SCRATCH/out.log", text)
        self.assertIn("win $HOME/Docs/a.txt", text)
        self.assertNotIn(user, text)
        self.assertNotIn("/private/tmp", text)
        self.assertNotIn("../", text)

    def test_agent_layout_paths(self):
        mod = load_module()
        repo = mod.RepoInfo("/nonexistent-repo-root")
        cases = {
            "$TMP/claude-501/s/829413965583/scratchpad/bm/x": "$SCRATCH/bm/x",
            "$TMP/claude-501/other/y": "$TMP/other/y",
            "$HOME/orca/projects/OpenUnifiedNPU at 0f99771": "$OUNPU_REPO at 0f99771",
            "$HOME/orca/projects/ARMBaremetalAI/tools": "$REPO/tools",
            "$HOME/orca/workspaces/ARMBaremetalAI/p22": "$WORKTREES/p22",
            "$HOME/orca/projects/ARMBaremetalAIx": "$HOME/orca/projects/ARMBaremetalAIx",
            "androidboot.cpuid=0x1234abcd x": "androidboot.cpuid=<redacted> x",
            "oled_wp=0a1b2c3d4e5f ok": "oled_wp=<redacted> ok",
            "oled_wp=<redacted>": "oled_wp=<redacted>",
        }
        for raw, want in cases.items():
            self.assertEqual(mod.sanitize_text(raw, {}, repo), want, raw)

    def test_binary_files_skipped_and_supported_text_extensions(self):
        serial = self.serial
        blob = (
            b"\x00\x01" + serial.encode() + b" /Us" + b"ers/"
            + self.user.encode() + b"/repo/x\n"
        )
        binary = self.write("docs/image.bin", blob)
        contents = {
            "docs/a.json": json.dumps({"adb_serial": serial}) + "\n",
            "docs/a.jsonl": json.dumps({"serial": serial}) + "\n",
            "docs/a.csv": "id,cmd\n1,adb -s " + serial + "\n",
            "docs/a.txt": "adb -s " + serial + "\n",
            "docs/a.log": "adb -s " + serial + "\n",
            "docs/a.md": "Run `adb -s " + serial + "` here\n",
            "docs/a.sh": "adb -s " + serial + " shell true\n",
            "docs/a.py": "serial = '" + serial + "'\n",
        }
        for rel, content in contents.items():
            self.write(rel, content)
        result = self.sanitize_all()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(binary.read_bytes(), blob)
        for rel in contents:
            text = (self.repo / rel).read_text(encoding="utf-8")
            self.assertNotIn(serial, text, rel)
            self.assertIn("device-A", text, rel)


class ScanProjectRulesTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="p23-scan-"))
        self.repo = self.tmp / "repo"
        self.repo.mkdir()
        self.serial = "0123" + "abcd"
        self.user = "fixtureuser"
        self.imei = "987654" + "321098765"
        self.mac = ":".join(["02", "00", "00", "00", "00", "01"])
        self.email = "fake" + "@" + "example.invalid"
        self.private_ip = "10." + "0.0.1"
        self.subprocess_env = None

    def tearDown(self):
        shutil.rmtree(str(self.tmp), ignore_errors=True)

    def _write_fixtures(self):
        fdir = self.repo / "fixtures"
        fdir.mkdir()
        (fdir / "adb.txt").write_text("\n".join([
            "adb" + " -s " + self.serial,
            "ANDROID_" + "SERIAL=" + self.serial,
            "--ser" + "ial=" + self.serial,
            "ro." + "serialno=" + self.serial,
            "adb: device '" + self.serial + "' not found",
            "adb-" + self.serial + "-r6VC2t._adb-tls-connect._tcp",
        ]) + "\n", encoding="utf-8")
        (fdir / "info.json").write_text(
            json.dumps({"serial": self.serial}) + "\n", encoding="utf-8"
        )
        (fdir / "paths.txt").write_text("\n".join([
            "/Us" + "ers/" + self.user + "/Desktop/file.txt",
            "/home/" + self.user + "/notes/a.txt",
            "/private/tmp/" + "claude-" + "501/s/1/scratch/x",
            "C:" + chr(92) + "Users" + chr(92) + self.user + chr(92) + "Docs",
        ]) + "\n", encoding="utf-8")
        private_key = (
            "-" * 5 + "BEGIN RSA " + "PRIVATE KEY" + "-" * 5
        )
        (fdir / "other.txt").write_text("\n".join([
            "imei: " + self.imei,
            "mac " + self.mac,
            "ip " + self.private_ip,
            "mail " + self.email,
            private_key,
            "store" + "Password = " + '"' + "fixture-only-value" + '"',
        ]) + "\n", encoding="utf-8")
        (fdir / "app.jks").write_bytes(b"\x00\x01fixture keystore placeholder")
        subprocess.check_call(
            ["git", "init", "-q"],
            cwd=str(self.repo),
        )
        subprocess.check_call(
            ["git", "config", "user.email", "fixture" + "@" + "example.invalid"],
            cwd=str(self.repo),
        )
        subprocess.check_call(
            ["git", "config", "user.name", "Fixture"],
            cwd=str(self.repo),
        )
        subprocess.check_call(["git", "add", "-A"], cwd=str(self.repo))
        subprocess.check_call(
            ["git", "commit", "-q", "-m", "fixture"], cwd=str(self.repo)
        )

    def _run_scan(self, *extra):
        env = dict(os.environ)
        # Hide external scanners for deterministic project-rule testing.
        env["PATH"] = "/usr/bin:/bin:/usr/sbin:/sbin"
        return subprocess.run(
            ["/bin/bash", str(SCAN_SCRIPT), "--repo-root", str(self.repo)]
            + list(extra),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            universal_newlines=True,
            env=env,
        )

    def test_project_rules_find_and_redact_runtime_fixtures(self):
        self._write_fixtures()
        result = self._run_scan()
        self.assertEqual(result.returncode, 1)
        lines = [l for l in result.stdout.splitlines() if l.strip()]
        self.assertTrue(lines)
        categories = set()
        for line in lines:
            parts = line.split("\t")
            self.assertEqual(len(parts), 4, line)
            category, path, lineno, digest = parts
            categories.add(category)
            self.assertRegex(digest, r"^[0-9a-f]{8}$")
            self.assertTrue(lineno.isdigit() and int(lineno) >= 1)
            self.assertTrue(path.startswith("fixtures/"), path)
        expected = {
            "adb-serial",
            "personal-path",
            "imei",
            "mac-address",
            "private-ipv4",
            "email",
            "private-key",
            "keystore-file",
            "store-password",
        }
        self.assertTrue(expected.issubset(categories), sorted(categories))
        combined = result.stdout + result.stderr
        for sensitive in (
            self.serial,
            self.user,
            self.imei,
            self.email,
            self.private_ip,
            self.mac,
        ):
            self.assertNotIn(sensitive, combined)

    def test_allowlist_controls_exit_status(self):
        self._write_fixtures()
        first = self._run_scan()
        categories = sorted({l.split("\t")[0] for l in first.stdout.splitlines()})
        allow = self.tmp / "allow.txt"
        allow.write_text(
            "".join("%s\t*\tfixture rule test\n" % c for c in categories),
            encoding="utf-8",
        )
        allowed = self._run_scan("--allowlist", str(allow))
        self.assertEqual(allowed.returncode, 0, allowed.stderr)
        self.assertEqual(
            allowed.stdout.splitlines(), first.stdout.splitlines()
        )


class ScanRuleFalsePositiveTests(unittest.TestCase):
    """Phase 23 integration: usage text, fake fixtures and property names."""

    def setUp(self):
        sys.path.insert(0, str(SECURITY_DIR))
        import scan_rules
        self.rules = scan_rules

    def test_serial_needs_a_digit_and_fake_prefix_is_skipped(self):
        self.assertIsNone(self.rules.valid_serial("needs"))
        self.assertIsNone(self.rules.valid_serial("FAKE" + "0001"))
        self.assertEqual(self.rules.valid_serial("0a1b" + "2c3d"), "0a1b2c3d")

    def test_store_password_literal_but_not_property_lookup(self):
        rx = self.rules._STORE_PASSWORD_RE
        self.assertEqual(rx.search('store' + 'Password = "x1y2z3"').group(1), "x1y2z3")
        self.assertEqual(rx.search('key' + 'Password "x1y2z3"').group(1), "x1y2z3")
        self.assertIsNone(rx.search('value("a.store' + 'Password") == null) add("b")'))


if __name__ == "__main__":
    unittest.main()
