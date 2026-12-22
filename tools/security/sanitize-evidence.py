#!/usr/bin/env python3
"""Sanitize tracked evidence files in place.

Replaces:
  * Android/ADB phone serials with a stable per-run alias (device-A,
    device-B, ...). The mapping lives only in memory and is never written.
  * Personal paths with $REPO/... when they point inside this repository,
    otherwise $HOME/... for user home paths and $TMP/... for
    /private/tmp/claude-* paths.
  * Wireless ADB mDNS names adb-<serial>-<suffix>... by replacing the serial
    portion with the same alias.

Numbers, 40-hex commit ids, 64-hex SHA-256 digests, token ids and timing
values are left untouched. Binary files are skipped. With --check the files
are not written and the exit status is 1 when anything would change.
"""

import argparse
import json
import os
import re
import subprocess
import sys


# ---------------------------------------------------------------------------
# Serial discovery


_SERIAL_TOKEN_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._:-]{3,}$")
_ALIAS_RE = re.compile(r"^device-[A-Z]+$")
_EMULATOR_RE = re.compile(r"^emulator-\d+$")
_WIRELESS_FULL_RE = re.compile(
    r"^adb-([A-Za-z0-9]+)-([A-Za-z0-9]+)\._adb-tls-connect\._tcp$"
)
_IGNORED_WORDS = {
    "null",
    "none",
    "true",
    "false",
    "redacted",
    "serial",
    "adb_serial",
    "android_serial",
    "device",
    "unknown",
}

_ADB_S_RE = re.compile(
    r"(?:adb|fastboot)\s+-s\s+(?:\"([^\"\n]+)\"|'([^'\n]+)'|([^\s;&|\"']+))"
)
_ANDROID_SERIAL_RE = re.compile(
    r"ANDROID_SERIAL(?::[-=]|[-=])\s*(?:\"([^\"\n]*)\"|'([^'\n]*)'|([^\s};\"'|&]+))"
)
_SERIAL_ARG_RE = re.compile(
    r"(?:^|\s)--serial(?:=|\s+)(?:\"([^\"\n]+)\"|'([^'\n]+)'|([^\s;&|\"']+))"
)
_JSON_SERIAL_RE = re.compile(
    r"[\"'](?:adb_)?serial(?:_?no)?[\"']\s*:\s*[\"']([^\"'\n]*)[\"']"
)
_RO_SERIAL_RE = re.compile(
    r"\b(?:ro\.serialno|androidboot\.serialno)\s*[=:]\s*"
    r"(?:\"([^\"\n]+)\"|'([^'\n]+)'|([A-Za-z0-9._-]+))"
)
_DEVICE_ERROR_RE = re.compile(
    r"adb: device\s+['\"`]?([^\s'\"`]+)['\"`]?\s+not found\b"
)
_WIRELESS_ADB_RE = re.compile(
    r"\badb-([A-Za-z0-9]+)-([A-Za-z0-9]+)\._adb-tls-connect\._tcp\b"
)
_PY_SERIAL_ASSIGN_RE = re.compile(
    r"^\s*serial\s*=\s*[\"']([^\"'\n]+)[\"']"
)


def _serial_value(raw):
    v = raw.strip()
    if "._adb-tls-connect._tcp" in v:
        m = _WIRELESS_FULL_RE.match(v)
        if not m:
            return None
        v = m.group(1)
    if len(v) < 4 or v.lower() in _IGNORED_WORDS:
        return None
    if _ALIAS_RE.match(v) or _EMULATOR_RE.match(v):
        return None
    if v[0] in "$<%{([-*":
        return None
    if "..." in v:
        return None
    if not _SERIAL_TOKEN_RE.match(v):
        return None
    # Same rule as scan_rules.valid_serial: real ADB serials contain digits,
    # and test fixtures use the FAKE prefix by convention.
    if not any(ch.isdigit() for ch in v) or v.upper().startswith("FAKE"):
        return None
    return v


def _iter_mentions(line):
    patterns = (
        _ADB_S_RE,
        _ANDROID_SERIAL_RE,
        _SERIAL_ARG_RE,
        _JSON_SERIAL_RE,
        _RO_SERIAL_RE,
        _DEVICE_ERROR_RE,
        _PY_SERIAL_ASSIGN_RE,
    )
    for pattern in patterns:
        for m in pattern.finditer(line):
            for g in m.groups():
                if g is not None:
                    v = _serial_value(g)
                    if v:
                        yield v
    for m in _WIRELESS_ADB_RE.finditer(line):
        v = _serial_value(m.group(1))
        if v:
            yield v


def _alias_for_index(index):
    n = index + 1
    letters = ""
    while n > 0:
        n, rem = divmod(n - 1, 26)
        letters = chr(ord("A") + rem) + letters
    return "device-" + letters


def discover_serials(texts):
    """Return {serial: alias} in deterministic first-seen order."""
    mapping = {}
    for _path, text in texts:
        for line in text.splitlines():
            for v in _iter_mentions(line):
                if v not in mapping:
                    mapping[v] = _alias_for_index(len(mapping))
    return mapping


# ---------------------------------------------------------------------------
# Repository root inference for personal paths


class RepoInfo:
    def __init__(self, root):
        self.root = os.path.abspath(root or ".")
        self.logical_root = os.path.abspath(root or ".")
        self.roots = []
        self.repo_names = set()
        self.tracked = set()
        self.top_components = set(["target"])
        self._load()

    def _add_root(self, path):
        if not path:
            return
        for p in (os.path.abspath(path), os.path.realpath(path)):
            p = p.rstrip("/")
            if p and p not in self.roots:
                self.roots.append(p)
            base = os.path.basename(p)
            if base:
                self.repo_names.add(base)
            parent = os.path.dirname(p)
            if parent and os.path.basename(parent) not in ("Users", "home", "tmp", ""):
                self.repo_names.add(os.path.basename(parent))

    def _load(self):
        self._add_root(self.root)
        try:
            top = subprocess.check_output(
                ["git", "-C", self.root, "rev-parse", "--show-toplevel"],
                stderr=subprocess.DEVNULL,
            ).decode("utf-8", "surrogateescape").strip()
            if top:
                self.logical_root = os.path.abspath(top)
                self._add_root(top)
        except (OSError, subprocess.CalledProcessError):
            pass
        try:
            wt = subprocess.check_output(
                ["git", "-C", self.root, "worktree", "list", "--porcelain"],
                stderr=subprocess.DEVNULL,
            ).decode("utf-8", "surrogateescape")
            for line in wt.splitlines():
                if line.startswith("worktree "):
                    self._add_root(line[len("worktree "):].strip())
        except (OSError, subprocess.CalledProcessError):
            pass
        try:
            out = subprocess.check_output(
                ["git", "-C", self.root, "ls-files", "-z"],
                stderr=subprocess.DEVNULL,
            )
            for raw in out.split(b"\0"):
                if not raw:
                    continue
                rel = raw.decode("utf-8", "surrogateescape").replace("\\", "/")
                self.tracked.add(rel)
                first = rel.split("/", 1)[0]
                if first:
                    self.top_components.add(first)
        except (OSError, subprocess.CalledProcessError):
            pass
        if os.path.isdir(self.root):
            try:
                for entry in os.listdir(self.root):
                    if entry != ".git":
                        self.top_components.add(entry)
            except OSError:
                pass
        # Parent folder names are common repo names for old checkouts; use only
        # when they are not generic container names.
        for r in list(self.roots):
            parent = os.path.dirname(r)
            base = os.path.basename(parent)
            if base and base not in ("Users", "home", "tmp", "var", "private"):
                self.repo_names.add(base)

    def inside_relative(self, raw_path):
        """Return repo-relative path if raw_path points inside the repo."""
        path = raw_path.replace("\\", "/")
        stripped = path.rstrip("/")
        trailing = "/" if path.endswith("/") and path != "/" else ""
        for root in self.roots:
            if stripped == root:
                return ""
            if stripped.startswith(root + "/"):
                rel = stripped[len(root) + 1:]
                return rel + trailing
        parts = stripped.split("/")
        # Look for a checkout/repo directory name in the path, then for a
        # top-level repository directory (including a sibling worktree).
        for i, part in enumerate(parts):
            if part in self.repo_names and i + 1 < len(parts):
                rest = parts[i + 1:]
                if not rest:
                    return trailing
                if rest[0] in self.top_components:
                    return "/".join(rest) + trailing
                for j in range(1, len(rest)):
                    if rest[j] in self.top_components:
                        return "/".join(rest[j:]) + trailing
        # Fallback: suffix that exactly names a tracked path or an existing
        # path below the repo root.
        for i in range(1, len(parts)):
            if parts[i] not in self.top_components:
                continue
            candidate = "/".join(parts[i:])
            if candidate in self.tracked or os.path.exists(
                os.path.join(self.root, candidate)
            ):
                return candidate + trailing
        return None


# ---------------------------------------------------------------------------
# Sanitization


_UNIX_PERSONAL_PATH_RE = re.compile(
    r"(?<![\w-])(?:(?:\.\./)+|/)(?:Users|home)/[A-Za-z0-9._-]+"
    r"(?:/[A-Za-z0-9._@+~%-]*)*"
)
_TMP_PERSONAL_PATH_RE = re.compile(
    r"(?<![\w-])(?:(?:\.\./)+|/)private/tmp/claude-[A-Za-z0-9._-]+"
    r"(?:/[A-Za-z0-9._@+~%-]*)*"
)
_WIN_PERSONAL_PATH_RE = re.compile(
    r"(?i)\bC:(?:\\\\|\\|/)Users(?:\\\\|\\|/)[A-Za-z0-9._-]+"
    r"(?:[\\/][A-Za-z0-9._@+~%-]+)*"
)


def _replace_unix_path(match, repo):
    full = match.group(0)
    marker = full.find("/Users/")
    if marker < 0:
        marker = full.find("/home/")
    abs_path = full[marker:] if marker >= 0 else full
    rel = repo.inside_relative(abs_path)
    if rel is not None:
        return "$REPO" + ("/" + rel if rel else "")
    parts = abs_path.split("/")
    # ['', 'Users'|'home', '<name>', ...segments]
    rest = "/".join(parts[3:])
    if full.endswith("/") and not rest.endswith("/"):
        rest += "/"
    return "$HOME" + ("/" + rest if rest else "")


def _replace_tmp_path(match, repo):
    full = match.group(0)
    idx = full.find("private/tmp/")
    abs_path = "/" + full[idx:] if idx >= 0 else full
    rel = repo.inside_relative(abs_path)
    if rel is not None:
        return "$REPO" + ("/" + rel if rel else "")
    rest = full[idx + len("private/tmp/"):] if idx >= 0 else full
    return "$TMP/" + rest


def _replace_win_path(match, repo):
    full = match.group(0)
    parts = [p for p in re.split(r"[\\/]+", full) if p]
    # ['C:', 'Users', '<name>', ...segments]
    rest = "/".join(parts[3:])
    if full.endswith(("\\", "/")):
        rest += "/"
    return "$HOME" + ("/" + rest if rest else "")


# Phase 23.1: owner- and agent-specific layout below $HOME/$TMP. These say
# which orchestration tool and AI-agent scratch directories produced a file
# (and the local user id), which is not needed to reproduce anything.
_AGENT_LAYOUT_RULES = (
    (re.compile(r"\$TMP/claude-[A-Za-z0-9._-]+/s/[0-9]+/scratch(?:pad)?(?![A-Za-z0-9_-])"),
     "$SCRATCH"),
    (re.compile(r"\$TMP/claude-[A-Za-z0-9._-]+(?![A-Za-z0-9._-])"), "$TMP"),
    (re.compile(r"\$HOME/orca/projects/OpenUnifiedNPU(?![A-Za-z0-9._-])"), "$OUNPU_REPO"),
    (re.compile(r"\$HOME/orca/projects/ARMBaremetalAI(?![A-Za-z0-9._-])"), "$REPO"),
    (re.compile(r"\$HOME/orca/workspaces/ARMBaremetalAI(?![A-Za-z0-9._-])"), "$WORKTREES"),
)


# Phase 23.1: per-unit hardware identifiers (see scan_rules._HW_UNIT_ID_RE).
_HW_UNIT_ID_RE = re.compile(
    r"((?:androidboot\.cpuid|oled_wp|ro\.boot\.cpuid)=\s*)(0x[0-9A-Fa-f]{6,}|[0-9A-Fa-f]{8,})"
)


def sanitize_text(text, serial_map, repo):
    text = _UNIX_PERSONAL_PATH_RE.sub(lambda m: _replace_unix_path(m, repo), text)
    text = _TMP_PERSONAL_PATH_RE.sub(lambda m: _replace_tmp_path(m, repo), text)
    text = _WIN_PERSONAL_PATH_RE.sub(lambda m: _replace_win_path(m, repo), text)
    for pattern, replacement in _AGENT_LAYOUT_RULES:
        text = pattern.sub(replacement, text)
    text = _HW_UNIT_ID_RE.sub(lambda m: m.group(1) + "<redacted>", text)
    for serial in sorted(serial_map, key=len, reverse=True):
        alias = serial_map[serial]
        pattern = re.compile(
            r"(?<![A-Za-z0-9])" + re.escape(serial) + r"(?![A-Za-z0-9])"
        )
        text = pattern.sub(lambda _m, a=alias: a, text)
    return text


def _is_binary(data):
    if b"\0" in data[:8192]:
        return True
    try:
        data.decode("utf-8")
    except UnicodeDecodeError:
        return True
    return False


def _check_json_valid(old_text, new_text, path):
    low = path.lower()
    if low.endswith(".json"):
        try:
            json.loads(old_text)
        except ValueError:
            return
        try:
            json.loads(new_text)
        except ValueError:
            raise SystemExit(
                "sanitize-evidence: refusing to write invalid JSON to %s" % path
            )
    elif low.endswith(".jsonl"):
        old_lines = [l for l in old_text.splitlines() if l.strip()]
        new_lines = [l for l in new_text.splitlines() if l.strip()]
        if len(old_lines) != len(new_lines):
            return
        old_ok = True
        for line in old_lines:
            try:
                json.loads(line)
            except ValueError:
                old_ok = False
                break
        if not old_ok:
            return
        for line in new_lines:
            try:
                json.loads(line)
            except ValueError:
                raise SystemExit(
                    "sanitize-evidence: refusing to write invalid JSONL to %s"
                    % path
                )


def collect_files(inputs):
    files = []
    seen = set()
    for item in inputs:
        if os.path.isdir(item):
            for dirpath, dirnames, filenames in os.walk(item):
                dirnames[:] = sorted(
                    d for d in dirnames if d not in (".git", "__pycache__")
                )
                for name in sorted(filenames):
                    full = os.path.join(dirpath, name)
                    if os.path.islink(full) or not os.path.isfile(full):
                        continue
                    key = os.path.realpath(full)
                    if key not in seen:
                        seen.add(key)
                        files.append(full)
        elif os.path.isfile(item) and not os.path.islink(item):
            key = os.path.realpath(item)
            if key not in seen:
                seen.add(key)
                files.append(item)
        else:
            raise SystemExit("sanitize-evidence: not a file or directory: %s" % item)
    return sorted(files)


def main(argv=None):
    parser = argparse.ArgumentParser(prog="sanitize-evidence.py")
    parser.add_argument("--check", action="store_true",
                        help="report files that would change; do not write")
    parser.add_argument("--repo-root", default="",
                        help="repository root used for $REPO path replacement")
    parser.add_argument("paths", nargs="+")
    args = parser.parse_args(argv)

    files = collect_files(args.paths)
    loaded = []  # (path, raw_bytes, text)
    for path in files:
        try:
            with open(path, "rb") as fh:
                raw = fh.read()
        except OSError as exc:
            raise SystemExit("sanitize-evidence: cannot read %s: %s" % (path, exc))
        if _is_binary(raw):
            continue
        loaded.append((path, raw, raw.decode("utf-8")))

    serial_map = discover_serials([(p, t) for p, _r, t in loaded])
    if args.repo_root:
        repo = RepoInfo(args.repo_root)
    else:
        try:
            top = subprocess.check_output(
                ["git", "rev-parse", "--show-toplevel"],
                stderr=subprocess.DEVNULL,
            ).decode("utf-8", "surrogateescape").strip()
        except (OSError, subprocess.CalledProcessError):
            top = os.getcwd()
        repo = RepoInfo(top)

    changed = []
    for path, raw, old_text in loaded:
        new_text = sanitize_text(old_text, serial_map, repo)
        if new_text == old_text:
            continue
        _check_json_valid(old_text, new_text, path)
        changed.append(path)
        if args.check:
            print("would-sanitize\t%s" % path)
        else:
            with open(path, "wb") as fh:
                fh.write(new_text.encode("utf-8"))
            print("sanitized\t%s" % path)

    if args.check and changed:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
