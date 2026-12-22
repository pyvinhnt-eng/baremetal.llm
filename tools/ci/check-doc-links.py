#!/usr/bin/env python3
"""Check repo-relative Markdown links without using the network.

Fenced code blocks are ignored.  Only relative links and images are checked
(external URLs, mailto:, and fragment-only links are skipped).  A link passes
when the path it names exists in this repository after stripping any #fragment
or ?query suffix.
"""
from __future__ import annotations

import os
import re
import subprocess
import sys
from urllib.parse import unquote

LINK_RE = re.compile(
    r"!?\[[^\]]*\]\(\s*(<[^>\n]*>|[^)\s]+)(?:\s+(?:\"[^\"]*\"|'[^']*'))?\s*\)"
)
REFDEF_RE = re.compile(r"^\s{0,3}\[[^\]]+\]:\s*(<[^>\n]*>|\S+)")
FENCE_RE = re.compile(r"^\s{0,3}(`{3,}|~{3,})")
SKIP_PREFIXES = (
    "#",
    "http://",
    "https://",
    "mailto:",
    "tel:",
    "data:",
    "ftp://",
)
SKIP_DIRS = {".git", "target", "node_modules"}


def git_markdown_files(root: str) -> list[str]:
    try:
        out = subprocess.check_output(
            ["git", "-C", root, "ls-files", "-z", "--", "*.md", "*.markdown"],
            stderr=subprocess.DEVNULL,
        )
    except (OSError, subprocess.CalledProcessError):
        found = []
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
            for name in filenames:
                if name.endswith((".md", ".markdown")):
                    found.append(
                        os.path.relpath(os.path.join(dirpath, name), root).replace(
                            os.sep, "/"
                        )
                    )
        return sorted(found)
    return sorted(
        n
        for n in out.decode("utf-8", "surrogateescape").split("\0")
        if n and os.path.isfile(os.path.join(root, n))
    )


def check_target(md_rel: str, raw: str, root: str) -> str | None:
    dest = raw.strip()
    if dest.startswith("<") and dest.endswith(">"):
        dest = dest[1:-1].strip()
    if not dest or dest.startswith(SKIP_PREFIXES) or "://" in dest:
        return None
    # Fragment-only and query-only links point within the same document.
    if dest.startswith(("#", "?")):
        return None
    path_part = dest.split("#", 1)[0].split("?", 1)[0]
    if not path_part:
        return None
    path_part = unquote(path_part)
    if path_part.startswith("/"):
        # Root-absolute Web paths are not repo-relative file references.
        return None
    base = os.path.dirname(md_rel)
    resolved = os.path.normpath(os.path.join(base, path_part)).replace(os.sep, "/")
    if resolved == ".." or resolved.startswith("../"):
        return f"escapes repository: {dest}"
    full = os.path.join(root, resolved)
    if not os.path.exists(full):
        return f"missing target: {dest}"
    return None


def main() -> int:
    root = os.path.abspath(
        sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "../..")
    )
    files = git_markdown_files(root)
    failures: list[str] = []
    checked = 0
    for rel in files:
        full = os.path.join(root, rel)
        try:
            text = open(full, "r", encoding="utf-8", errors="replace").read()
        except OSError as exc:
            failures.append(f"{rel}: cannot read: {exc}")
            continue
        fence: str | None = None
        fence_len = 0
        for lineno, line in enumerate(text.splitlines(), 1):
            m = FENCE_RE.match(line)
            if m:
                marker = m.group(1)
                if fence is None:
                    fence = marker[0]
                    fence_len = len(marker)
                    continue
                if marker[0] == fence and len(marker) >= fence_len:
                    fence = None
                    fence_len = 0
                    continue
            if fence is not None:
                continue
            # Inline code spans may contain brackets that look like links.
            scan_line = re.sub(r"(`+)(.+?)\1", "", line)
            candidates = [x.group(1) for x in LINK_RE.finditer(scan_line)]
            ref = REFDEF_RE.match(scan_line)
            if ref:
                candidates.append(ref.group(1))
            for raw in candidates:
                checked += 1
                problem = check_target(rel, raw, root)
                if problem:
                    failures.append(f"{rel}:{lineno}: broken relative link '{raw}' ({problem})")
    if failures:
        for failure in failures:
            print(failure, file=sys.stderr)
        print(f"check-doc-links: FAIL ({len(failures)} broken of {checked} relative links in {len(files)} files)")
        return 1
    print(f"check-doc-links: PASS ({checked} relative links in {len(files)} markdown files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
