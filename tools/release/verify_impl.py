#!/usr/bin/env python3
"""Verify an exported public snapshot without touching its contents."""
from __future__ import annotations

import argparse
import collections
import errno
import hashlib
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
DEFAULT_TRUSTED_ROOT = os.path.abspath(os.path.join(SCRIPT_DIR, "..", ".."))
if SCRIPT_DIR not in sys.path:
    sys.path.insert(0, SCRIPT_DIR)

from export_policy import (  # noqa: E402
    PolicyError,
    contains_private_key,
    match_forbidden_path,
    match_pattern,
    parse_manifest,
)

METADATA_FILES = {"EXPORT-MANIFEST.txt", "EXPORT-SOURCE.txt"}


def sha256_file(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as fh:
        while True:
            chunk = fh.read(1024 * 1024)
            if not chunk:
                break
            digest.update(chunk)
    return digest.hexdigest()


def file_contains_private_key(path: str) -> bool:
    overlap = 64
    tail = b""
    with open(path, "rb") as fh:
        while True:
            chunk = fh.read(1024 * 1024)
            if not chunk:
                break
            window = tail + chunk
            if contains_private_key(window):
                return True
            tail = window[-overlap:]
    return False


def walk_export(root: str):
    """Return (files, symlinks, git_paths, dirs) relative POSIX paths."""
    files = []
    symlinks = []
    git_paths = []
    dirs = []
    for dirpath, dirnames, filenames in os.walk(root, topdown=True, followlinks=False):
        dirnames.sort()
        filenames.sort()
        rel_dir = os.path.relpath(dirpath, root).replace(os.sep, "/")
        if rel_dir == ".":
            rel_dir = ""
        keep_dirs = []
        for name in list(dirnames):
            full = os.path.join(dirpath, name)
            rel = (rel_dir + "/" + name) if rel_dir else name
            if name == ".git":
                git_paths.append(rel)
                continue
            if os.path.islink(full):
                symlinks.append(rel)
                continue
            dirs.append(rel)
            keep_dirs.append(name)
        dirnames[:] = keep_dirs
        for name in filenames:
            full = os.path.join(dirpath, name)
            rel = (rel_dir + "/" + name) if rel_dir else name
            if name == ".git":
                git_paths.append(rel)
                continue
            if os.path.islink(full):
                symlinks.append(rel)
            elif os.path.isfile(full):
                files.append(rel)
        # A nested .git file (e.g. linked worktree pointer) is also metadata.
        for name in filenames:
            if name == ".git":
                rel = (rel_dir + "/" + name) if rel_dir else name
                if rel not in git_paths:
                    git_paths.append(rel)
    return files, symlinks, git_paths, dirs


def parse_export_manifest(path: str):
    errors = []
    entries = []
    try:
        with open(path, "r", encoding="utf-8") as fh:
            lines = fh.read().splitlines()
    except OSError as exc:
        return [], ["cannot read EXPORT-MANIFEST.txt: %s" % exc]
    seen = set()
    for lineno, line in enumerate(lines, 1):
        parts = line.split("  ", 2)
        if len(parts) != 3:
            errors.append("line %d: expected 'sha256  mode  path'" % lineno)
            continue
        digest, mode, rel = parts
        if len(digest) != 64 or any(c not in "0123456789abcdef" for c in digest):
            errors.append("line %d: invalid sha256" % lineno)
        if mode not in ("100644", "100755", "120000"):
            errors.append("line %d: unsupported mode %s" % (lineno, mode))
        if (
            not rel
            or rel.startswith("/")
            or ".." in rel.split("/")
            or "\n" in rel
        ):
            errors.append("line %d: unsafe path" % lineno)
        if rel in seen:
            errors.append("line %d: duplicate path %s" % (lineno, rel))
        seen.add(rel)
        entries.append((digest, mode, rel))
    paths = [rel for _d, _m, rel in entries]
    if paths != sorted(paths, key=lambda p: p.encode("utf-8", "surrogateescape")):
        errors.append("manifest is not sorted in LC_ALL=C path order")
    return entries, errors


def load_policy(trusted_root: str):
    candidate = os.path.join(trusted_root, "tools", "release", "public-manifest.toml")
    policy = parse_manifest(candidate)
    return policy, candidate, sha256_file(candidate)


def check_export_source(root: str, manifest_sha256):
    errors = []
    path = os.path.join(root, "EXPORT-SOURCE.txt")
    try:
        with open(path, "r", encoding="utf-8") as fh:
            lines = fh.read().splitlines()
    except OSError as exc:
        return ["cannot read EXPORT-SOURCE.txt: %s" % exc]
    values = {}
    for lineno, line in enumerate(lines, 1):
        if not line.strip():
            continue
        if "=" not in line:
            errors.append("EXPORT-SOURCE.txt line %d: expected key=value" % lineno)
            continue
        key, value = line.split("=", 1)
        if key in values:
            errors.append("EXPORT-SOURCE.txt line %d: duplicate key %s" % (lineno, key))
        values[key] = value
    for key in ("source_commit", "source_commit_date", "manifest_sha256", "tool_version"):
        if key not in values:
            errors.append("EXPORT-SOURCE.txt missing %s" % key)
    source_commit = values.get("source_commit")
    if source_commit is not None and not re.fullmatch(r"[0-9a-f]{40,64}", source_commit):
        errors.append("EXPORT-SOURCE.txt invalid source_commit: %s" % source_commit)
    source_date = values.get("source_commit_date")
    if source_date is not None and not re.fullmatch(
        r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z", source_date
    ):
        errors.append("EXPORT-SOURCE.txt invalid source_commit_date: %s" % source_date)
    tool_version = values.get("tool_version")
    if tool_version is not None and not tool_version.strip():
        errors.append("EXPORT-SOURCE.txt empty tool_version")
    recorded = values.get("manifest_sha256")
    if recorded is not None:
        if len(recorded) != 64 or any(c not in "0123456789abcdef" for c in recorded):
            errors.append("EXPORT-SOURCE.txt invalid manifest_sha256: %s" % recorded)
        elif manifest_sha256 is not None and recorded != manifest_sha256:
            errors.append(
                "EXPORT-SOURCE.txt manifest_sha256 mismatch: recorded %s, manifest used %s"
                % (recorded, manifest_sha256)
            )
    return errors


def check_excluded_paths(files, symlinks, policy):
    errors = []
    for rel in sorted(set(files) | set(symlinks) | METADATA_FILES):
        for rule in policy["excludes"]:
            if match_pattern(rel, rule["pattern"]):
                errors.append("excluded path present: %s (%s)" % (rel, rule["reason"]))
                break
    return errors


def check_manifest_and_files(root: str, files, symlinks):
    errors = []
    manifest_path = os.path.join(root, "EXPORT-MANIFEST.txt")
    entries, parse_errors = parse_export_manifest(manifest_path)
    errors.extend(parse_errors)
    file_set = set(files)
    link_set = set(symlinks)
    for digest, mode, rel in entries:
        full = os.path.join(root, *rel.split("/"))
        if mode == "120000":
            if rel not in link_set:
                errors.append("missing symlink: %s" % rel)
                continue
            target = os.readlink(full).encode("utf-8", "surrogateescape")
            if hashlib.sha256(target).hexdigest() != digest:
                errors.append("sha256 mismatch: %s" % rel)
            continue
        if rel not in file_set:
            errors.append("missing file: %s" % rel)
            continue
        st = os.lstat(full)
        if not stat.S_ISREG(st.st_mode):
            errors.append("not a regular file: %s" % rel)
            continue
        expected_mode = 0o755 if mode == "100755" else 0o644
        if stat.S_IMODE(st.st_mode) != expected_mode:
            errors.append(
                "mode mismatch: %s (expected %o, got %o)"
                % (rel, expected_mode, stat.S_IMODE(st.st_mode))
            )
        if sha256_file(full) != digest:
            errors.append("sha256 mismatch: %s" % rel)
    if not os.path.isfile(os.path.join(root, "EXPORT-SOURCE.txt")):
        errors.append("missing EXPORT-SOURCE.txt")
    return errors, entries


def check_unlisted(root: str, files, symlinks, manifest_entries):
    listed = {rel for _d, _m, rel in manifest_entries}
    actual = set(files) | set(symlinks)
    unlisted = sorted(actual - METADATA_FILES - listed)
    return ["file not in manifest: %s" % rel for rel in unlisted]


def check_forbidden(root: str, files, symlinks, policy):
    errors = []
    for rel in sorted(set(files) | set(symlinks) | METADATA_FILES):
        rule = match_forbidden_path(rel, policy)
        if rule is not None:
            errors.append("forbidden path: %s (%s)" % (rel, rule["reason"]))
    for rel in sorted(files):
        full = os.path.join(root, *rel.split("/"))
        try:
            if file_contains_private_key(full):
                errors.append("private key block: %s" % rel)
        except OSError as exc:
            errors.append("cannot read %s: %s" % (rel, exc))
    return errors


def check_symlinks(root: str, symlinks):
    errors = []
    root_real = os.path.realpath(root)
    for rel in sorted(symlinks):
        full = os.path.join(root, *rel.split("/"))
        try:
            target = os.readlink(full)
        except OSError as exc:
            errors.append("%s: cannot read link: %s" % (rel, exc))
            continue
        if not target or target.startswith(("/", "\\")):
            errors.append("%s -> %s: escapes export" % (rel, target))
            continue
        # Resolve the link the way the OS will, including every directory
        # component before and after "..".
        real = os.path.realpath(full)
        if real != root_real and not real.startswith(root_real + os.sep):
            errors.append("%s -> %s: resolves outside export" % (rel, target))
            continue
        try:
            os.stat(full)
        except OSError as exc:
            if exc.errno == errno.ELOOP:
                errors.append("%s -> %s: symlink loop" % (rel, target))
            else:
                errors.append("%s -> %s: target missing or loop" % (rel, target))
    return errors


def check_doc_links(root: str, trusted_root: str):
    script = os.path.join(trusted_root, "tools", "ci", "check-doc-links.py")
    if not os.path.isfile(script):
        return False, ["tools/ci/check-doc-links.py not found in trusted root"], None
    env = os.environ.copy()
    env["GIT_CEILING_DIRECTORIES"] = os.path.dirname(os.path.abspath(root))
    proc = subprocess.run(
        ["python3", script, root],
        cwd=root,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        errors="replace",
    )
    output = (proc.stdout + proc.stderr).strip()
    lines = [line for line in output.splitlines() if line.strip()]
    summary = lines[-1] if lines else "no output"
    details = [summary]
    if proc.returncode != 0:
        details = lines[:20]
    return proc.returncode == 0, details, summary


def scanner_version(tool: str) -> str:
    args = [tool, "version"] if tool == "gitleaks" else [tool, "--version"]
    try:
        proc = subprocess.run(
            args,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            errors="replace",
            timeout=10,
        )
    except (OSError, subprocess.TimeoutExpired):
        return "unknown"
    if proc.returncode != 0:
        return "unknown"
    lines = [line.strip() for line in proc.stdout.splitlines() if line.strip()]
    return lines[0] if lines else "unknown"


def trusted_scanner_summary() -> str:
    parts = []
    for tool in ("gitleaks", "trufflehog"):
        if shutil.which(tool) is None:
            parts.append("%s=missing" % tool)
        else:
            parts.append("%s=%s" % (tool, scanner_version(tool)))
    return "scanners: " + ", ".join(parts)


def check_security_scan(root: str, trusted_root: str):
    scan_script = os.path.join(trusted_root, "tools", "security", "scan-repo.sh")
    rules_script = os.path.join(trusted_root, "tools", "security", "scan_rules.py")
    allowlist = os.path.join(trusted_root, "tools", "security", "allowlist.txt")
    for label, path in (
        ("tools/security/scan-repo.sh", scan_script),
        ("tools/security/scan_rules.py", rules_script),
        ("tools/security/allowlist.txt", allowlist),
    ):
        if not os.path.isfile(path):
            return False, ["%s not found in trusted root" % label], None
    tmp = tempfile.mkdtemp(prefix="verify-export-git.")
    try:
        git_home = os.path.join(tmp, "repo")
        subprocess.run(["git", "init", "-q", git_home], check=True)
        env = os.environ.copy()
        env["GIT_DIR"] = os.path.join(git_home, ".git")
        env["GIT_WORK_TREE"] = root
        env["GIT_INDEX_FILE"] = os.path.join(git_home, "index")
        env.pop("GIT_COMMON_DIR", None)
        env.pop("GIT_OBJECT_DIRECTORY", None)
        env.pop("GIT_ALTERNATE_OBJECT_DIRECTORIES", None)
        add = subprocess.run(
            ["git", "-C", root, "add", "-A", "--", "."],
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            errors="replace",
        )
        if add.returncode != 0:
            return False, ["cannot index export for scan: %s" % add.stderr.strip()], None
        proc = subprocess.run(
            [
                "bash",
                scan_script,
                "--repo-root",
                root,
                "--allowlist",
                allowlist,
            ],
            cwd=root,
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            errors="replace",
        )
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    findings = []
    for line in proc.stdout.splitlines():
        if line.count("\t") >= 3:
            findings.append(line)
    counts = collections.Counter(line.split("\t", 1)[0] for line in findings)
    summary_parts = ["%s=%d" % (cat, counts[cat]) for cat in sorted(counts)]
    summary = "findings: %d%s" % (
        len(findings),
        (" (" + ", ".join(summary_parts) + ")") if summary_parts else "",
    )
    details = [summary, trusted_scanner_summary()]
    if proc.returncode != 0:
        if proc.stderr.strip():
            details.extend(proc.stderr.strip().splitlines()[:10])
        details.extend(findings[:20])
    return proc.returncode == 0, details, summary


def main(argv=None) -> int:
    if argv is None:
        argv = sys.argv[1:]
    parser = argparse.ArgumentParser(
        prog="verify-export.sh",
        description=(
            "Verify an exported public snapshot using tooling from the trusted "
            "repository root."
        ),
    )
    parser.add_argument("directory", help="export directory to verify")
    parser.add_argument(
        "--trusted-root",
        default=DEFAULT_TRUSTED_ROOT,
        help=(
            "repository root providing the policy manifest, allowlist, doc-link "
            "checker and scanner scripts (default: the repository containing this "
            "script)"
        ),
    )
    parser.add_argument(
        "--allow-missing-scanners",
        action="store_true",
        help=(
            "print a WARNING and continue when gitleaks or trufflehog is not "
            "installed instead of blocking"
        ),
    )
    args = parser.parse_args(argv)
    root = os.path.abspath(args.directory)
    if not os.path.isdir(root):
        print("verify-export: not a directory: %s" % args.directory, file=sys.stderr)
        return 2
    trusted_root = os.path.abspath(args.trusted_root)
    if not os.path.isdir(trusted_root):
        print(
            "verify-export: trusted root is not a directory: %s" % args.trusted_root,
            file=sys.stderr,
        )
        return 2
    root_real = os.path.realpath(root)
    trusted_real = os.path.realpath(trusted_root)
    if trusted_real == root_real or trusted_real.startswith(root_real + os.sep):
        print(
            "verify-export: trusted root must be outside the export directory: %s"
            % args.trusted_root,
            file=sys.stderr,
        )
        return 2

    missing_scanners = [
        tool for tool in ("gitleaks", "trufflehog") if shutil.which(tool) is None
    ]
    if missing_scanners:
        if not args.allow_missing_scanners:
            for tool in missing_scanners:
                print("BLOCKED: %s not installed" % tool)
            return 2
        for tool in missing_scanners:
            print(
                "WARNING: %s not installed; continuing without it "
                "(--allow-missing-scanners)" % tool
            )

    files, symlinks, git_paths, _dirs = walk_export(root)
    results = []

    results.append(
        (
            "no-.git-dir",
            not git_paths,
            [] if not git_paths else ["found .git metadata: %s" % ", ".join(sorted(git_paths))],
        )
    )

    policy = None
    policy_error = None
    policy_manifest_sha = None
    try:
        policy, _policy_path, policy_manifest_sha = load_policy(trusted_root)
    except (OSError, PolicyError) as exc:
        policy_error = str(exc)

    manifest_errors, manifest_entries = check_manifest_and_files(root, files, symlinks)
    results.append(("manifest-sha256-and-mode", not manifest_errors, manifest_errors))
    unlisted_errors = check_unlisted(root, files, symlinks, manifest_entries)
    results.append(("no-unlisted-files", not unlisted_errors, unlisted_errors))

    source_errors = check_export_source(root, policy_manifest_sha)
    if policy is None:
        source_errors.append(
            "cannot verify manifest_sha256: policy manifest error: %s" % policy_error
        )
    results.append(("export-source-manifest-sha256", not source_errors, source_errors))

    if policy is None:
        results.append(
            ("no-excluded-paths", False, ["policy manifest error: %s" % policy_error])
        )
        results.append(
            ("no-forbidden-patterns", False, ["policy manifest error: %s" % policy_error])
        )
    else:
        excluded_errors = check_excluded_paths(files, symlinks, policy)
        results.append(("no-excluded-paths", not excluded_errors, excluded_errors))
        forbidden_errors = check_forbidden(root, files, symlinks, policy)
        results.append(("no-forbidden-patterns", not forbidden_errors, forbidden_errors))

    symlink_errors = check_symlinks(root, symlinks)
    results.append(("no-symlink-escapes", not symlink_errors, symlink_errors))

    ok, details, _summary = check_doc_links(root, trusted_root)
    results.append(("check-doc-links", ok, details))

    ok, details, _summary = check_security_scan(root, trusted_root)
    results.append(("scan-repo-tree", ok, details))

    all_pass = True
    for name, ok, details in results:
        if not ok:
            all_pass = False
        print("%s %s" % ("PASS" if ok else "FAIL", name))
        for line in details:
            print("  " + line)
    return 0 if all_pass else 1


if __name__ == "__main__":
    sys.exit(main())
