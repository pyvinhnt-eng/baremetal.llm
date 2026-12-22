#!/usr/bin/env python3
# Safety guard (F16-17, extended in Phase 23C): fail if a tracked script or
# kernel/platform Rust file contains a persistent device-write command.
# RAM-only `fastboot boot` and read-only adb commands are allowed; comments
# are ignored. Shared by tools/verify.sh, tools/verify-public.sh and CI.
# Scans tracked files only (git ls-files), so caches such as Python virtual
# environments under tools/models/.cache are not read.
import os
import re
import sys

ROOT = "."
SKIP_DIRS = {".git", "target", "node_modules", "build", "dist"}
FASTBOOT_WRITE = re.compile(
    r"\bfastboot\b[ \t]+(?:(?:-s[ \t]+\S+|--?[A-Za-z0-9_-]+(?:=\S+)?)[ \t]+)*"
    r"(?:flash|erase|format|update|oem|flashing|--set-active|set[_-]active)\b",
    re.IGNORECASE,
)
FASTBOOT_VAR_WRITE = re.compile(
    r"\$\{?(?:FASTBOOT|fastboot)\}?[ \t]+(?:flash|erase|format|update|oem|flashing|--set-active|set[_-]active)\b"
)
# `dd` writing to a device node, except harmless sinks (/dev/null etc.).
DD_DEVICE_WRITE = re.compile(
    r"\bdd\b[^\n]*\bof=/dev/(?!null\b|zero\b|stdout\b|stderr\b)"
)
# Device/storage destructive commands (Phase 23C deliverable 4).
ADB_SHELL_DD = re.compile(r"\badb\b[^\n]*\bshell\b[^\n]*\bdd\b")
MKFS = re.compile(r"\bmkfs(?:\.[A-Za-z0-9_+-]+)?\b")
WIPE = re.compile(r"\bwipe\b")

import subprocess

try:
    tracked = subprocess.run(
        ["git", "ls-files", "-z"], check=True, capture_output=True
    ).stdout.decode().split("\0")
except (OSError, subprocess.CalledProcessError):
    tracked = []
    for dirpath, dirnames, filenames in os.walk(ROOT):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS and d != ".cache"]
        tracked += [os.path.join(dirpath, n) for n in filenames]

files = []
for rel in sorted(set(os.path.normpath(t) for t in tracked if t)):
    name = os.path.basename(rel)
    if not os.path.isfile(rel) or any(part in SKIP_DIRS for part in rel.split(os.sep)):
        continue
    if name.endswith((".sh", ".py", ".rs")):
        if rel in ("tools/verify.sh", "tools/ci/device-write-guard.py"):
            continue
        if name.endswith((".sh", ".py")):
            files.append(rel)
        elif name.endswith(".rs") and (rel.startswith("kernel/") or rel.startswith("platform/")):
            files.append(rel)

violations = []
for path in sorted(files):
    with open(path, "r", encoding="utf-8", errors="replace") as handle:
        for lineno, line in enumerate(handle, 1):
            stripped = line.lstrip()
            if stripped.startswith(("#", "//", "/*", "*")):
                continue
            code = line
            if path.endswith((".sh", ".py")):
                # Drop a trailing shell/python comment outside quotes.
                quote = None
                escaped = False
                for i, ch in enumerate(code):
                    if escaped:
                        escaped = False
                        continue
                    if ch == "\\" and quote != "'":
                        escaped = True
                        continue
                    if quote:
                        if ch == quote:
                            quote = None
                    elif ch in ("'", '"'):
                        quote = ch
                    elif ch == "#":
                        code = code[:i]
                        break
            elif path.endswith(".rs"):
                # Drop line comments (//...) for Rust sources.
                code = code.split("//", 1)[0]
            if (
                FASTBOOT_WRITE.search(code)
                or FASTBOOT_VAR_WRITE.search(code)
                or DD_DEVICE_WRITE.search(code)
                or ADB_SHELL_DD.search(code)
                or MKFS.search(code)
                or WIPE.search(code)
            ):
                violations.append(f"{path}:{lineno}:{line.rstrip()}")

if violations:
    print("safety guard: forbidden device-write command pattern(s):", file=sys.stderr)
    for v in violations:
        print(v, file=sys.stderr)
    sys.exit(1)
print(f"safety guard: scanned {len(files)} files, no forbidden device-write commands")
