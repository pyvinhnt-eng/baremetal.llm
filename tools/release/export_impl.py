#!/usr/bin/env python3
"""Export a clean public snapshot of a commit without its .git directory."""
from __future__ import annotations

import argparse
import hashlib
import os
import shutil
import subprocess
import sys

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
if SCRIPT_DIR not in sys.path:
    sys.path.insert(0, SCRIPT_DIR)

from export_policy import (  # noqa: E402
    PolicyError,
    TOOL_VERSION,
    contains_private_key,
    match_forbidden_path,
    match_pattern,
    parse_manifest,
)

SUPPORTED_MODES = {"100644", "100755", "120000"}


def fail(message: str, code: int = 2) -> None:
    print("export-public: " + message, file=sys.stderr)
    sys.exit(code)


def run_git(root: str, args, input_bytes=None, check=True, env_tz_utc=False):
    env = dict(os.environ, TZ="UTC") if env_tz_utc else None
    proc = subprocess.run(
        ["git", "-C", root] + list(args),
        input=input_bytes,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if check and proc.returncode != 0:
        detail = proc.stderr.decode("utf-8", "replace").strip()
        fail("git %s failed: %s" % (" ".join(args[:2]), detail))
    return proc


def find_repo_root() -> str:
    proc = subprocess.run(
        ["git", "rev-parse", "--show-toplevel"],
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )
    if proc.returncode == 0:
        return proc.stdout.decode("utf-8", "surrogateescape").strip()
    fallback = os.path.abspath(os.path.join(SCRIPT_DIR, "..", ".."))
    return fallback


def read_tree(root: str, commit: str):
    proc = run_git(root, ["ls-tree", "-r", "-z", "--full-tree", commit])
    entries = []
    for record in proc.stdout.split(b"\0"):
        if not record:
            continue
        meta, sep, raw_path = record.partition(b"\t")
        if not sep:
            fail("unexpected git ls-tree output")
        parts = meta.split()
        if len(parts) != 3:
            fail("unexpected git ls-tree metadata")
        mode = parts[0].decode("ascii")
        obj_type = parts[1].decode("ascii")
        obj_id = parts[2].decode("ascii")
        path = raw_path.decode("utf-8", "surrogateescape")
        if not path or path.startswith("/") or ".." in path.split("/"):
            fail("refusing unsafe path in commit: %r" % path)
        if obj_type != "blob":
            fail("unsupported %s entry at %s" % (obj_type, path))
        if mode not in SUPPORTED_MODES:
            fail("unsupported file mode %s at %s" % (mode, path))
        entries.append((path, mode, obj_id))
    return entries


def read_blobs(root: str, entries):
    unique = []
    seen = set()
    for _path, _mode, obj_id in entries:
        if obj_id not in seen:
            seen.add(obj_id)
            unique.append(obj_id)
    blobs = {}
    proc = subprocess.Popen(
        ["git", "-C", root, "cat-file", "--batch"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    try:
        for obj_id in unique:
            assert proc.stdin is not None and proc.stdout is not None
            proc.stdin.write(obj_id.encode("ascii") + b"\n")
            proc.stdin.flush()
            header = proc.stdout.readline()
            parts = header.split()
            if len(parts) < 3 or parts[1] != b"blob":
                fail("cannot read blob %s" % obj_id)
            size = int(parts[2])
            data = proc.stdout.read(size)
            if len(data) != size:
                fail("short read for blob %s" % obj_id)
            proc.stdout.read(1)
            blobs[obj_id] = data
    finally:
        if proc.stdin:
            proc.stdin.close()
        if proc.stdout:
            proc.stdout.close()
        proc.wait()
    if proc.returncode != 0:
        fail("git cat-file --batch failed")
    return blobs


def resolve_symlink_in_tree(link_path, symlink_targets, file_paths, dir_paths):
    """Resolve link_path like the OS would, following symlinks in every path
    component of the virtual exported tree.

    Returns (resolved_path, error), where error is None, "loop", "escapes" or
    "missing".
    """
    stack = []
    pending = link_path.split("/")
    hops = 0
    while pending:
        component = pending.pop(0)
        if component in ("", "."):
            continue
        if component == "..":
            if not stack:
                return None, "escapes"
            stack.pop()
            continue
        candidate_parts = stack + [component]
        candidate = "/".join(candidate_parts)
        if candidate in symlink_targets:
            hops += 1
            if hops > 40:
                return None, "loop"
            target = symlink_targets[candidate]
            if not target or target.startswith(("/", "\\")):
                return None, "escapes"
            # The target is relative to the directory containing the link.
            pending = target.split("/") + pending
            continue
        if candidate in file_paths:
            if any(part not in ("", ".") for part in pending):
                return None, "missing"
            return candidate, None
        if candidate in dir_paths:
            stack = candidate_parts
            continue
        return None, "missing"
    return "/".join(stack), None


def validate_symlinks(included, blobs):
    symlink_targets = {}
    for path, mode, obj_id in included:
        if mode != "120000":
            continue
        target = blobs[obj_id].decode("utf-8", "surrogateescape")
        if not target or "\n" in target:
            fail("invalid symlink target at %s" % path)
        symlink_targets[path] = target

    file_paths = {path for path, mode, _obj in included if mode != "120000"}
    dir_paths = set()
    for path in file_paths | set(symlink_targets):
        parts = path.split("/")
        for idx in range(1, len(parts)):
            dir_paths.add("/".join(parts[:idx]))

    for link_path in sorted(symlink_targets, key=lambda p: p.encode("utf-8", "surrogateescape")):
        target = symlink_targets[link_path]
        if target.startswith("/") or target.startswith("\\"):
            fail("symlink escapes export at %s -> %s" % (link_path, target))
        _resolved, error = resolve_symlink_in_tree(
            link_path, symlink_targets, file_paths, dir_paths
        )
        if error == "loop":
            fail("symlink loop at %s" % link_path)
        if error == "escapes":
            fail("symlink escapes export at %s -> %s" % (link_path, target))
        if error == "missing":
            fail(
                "symlink target is outside the exported tree at %s -> %s"
                % (link_path, target)
            )
    return symlink_targets


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        prog="export-public.sh",
        description="Export a clean public snapshot of a commit.",
    )
    parser.add_argument("--commit", required=True, help="commit or revision to export")
    parser.add_argument("--out", required=True, help="output directory")
    parser.add_argument("--manifest", default=None, help="export policy manifest")
    parser.add_argument("--dry-run", action="store_true", help="report only, write nothing")
    args = parser.parse_args(argv)

    root = find_repo_root()
    manifest_path = args.manifest or os.path.join(SCRIPT_DIR, "public-manifest.toml")
    manifest_path = os.path.abspath(manifest_path)
    if not os.path.isfile(manifest_path):
        fail("manifest not found: %s" % manifest_path)

    try:
        with open(manifest_path, "rb") as fh:
            manifest_bytes = fh.read()
        policy = parse_manifest(manifest_path)
    except (OSError, PolicyError) as exc:
        fail(str(exc))
    manifest_sha = hashlib.sha256(manifest_bytes).hexdigest()

    resolved = run_git(root, ["rev-parse", "--verify", "--quiet", args.commit + "^{commit}"], check=False)
    if resolved.returncode != 0:
        fail("unknown commit: %s" % args.commit)
    commit = resolved.stdout.decode("ascii").strip()
    head = run_git(root, ["rev-parse", "--verify", "HEAD"], check=False)
    head_sha = head.stdout.decode("ascii").strip() if head.returncode == 0 else ""
    if commit == head_sha:
        status = run_git(
            root, ["status", "--porcelain", "--untracked-files=normal"], check=False
        )
        if status.returncode == 0 and status.stdout.strip():
            fail("refusing to export HEAD from a dirty worktree; commit or clean first")

    # UTC, so the snapshot does not record the committer's local time zone.
    commit_date_proc = run_git(
        root, ["show", "-s", "--date=format-local:%Y-%m-%dT%H:%M:%SZ", "--format=%cd", commit],
        env_tz_utc=True,
    )
    commit_date = commit_date_proc.stdout.decode("utf-8", "replace").strip()
    if not commit_date:
        fail("cannot read source commit date")

    entries = read_tree(root, commit)

    forbidden_hits = []
    for path, _mode, _obj in entries:
        rule = match_forbidden_path(path, policy)
        if rule is not None:
            forbidden_hits.append((path, rule["reason"]))
    if forbidden_hits:
        for path, reason in forbidden_hits:
            print("export-public: forbidden file at commit: %s (%s)" % (path, reason), file=sys.stderr)
        fail("refusing to export: forbidden files present at commit", 1)

    excludes = list(policy["excludes"])
    integrations_excluded = False
    if not policy["options"]["include_ounpu_integrations"]:
        integrations_excluded = True
        excludes.append(
            {
                "pattern": "integrations/",
                "reason": "optional OpenUnifiedNPU adapters disabled by "
                "include_ounpu_integrations=false; documentation referencing "
                "integrations/ is affected",
            }
        )

    included = []
    excluded = []
    for entry in entries:
        path = entry[0]
        matched_reason = None
        for rule in excludes:
            if match_pattern(path, rule["pattern"]):
                matched_reason = rule["reason"]
                break
        if matched_reason is not None:
            excluded.append((path, matched_reason))
        else:
            included.append(entry)

    # The generated metadata files live at the root and must not collide with
    # tracked content.
    included_paths = {path for path, _mode, _obj in included}
    for meta_name in ("EXPORT-MANIFEST.txt", "EXPORT-SOURCE.txt"):
        if meta_name in included_paths:
            fail("tracked file collides with generated metadata: %s" % meta_name)

    blobs = read_blobs(root, entries)

    for path, _mode, obj_id in entries:
        if contains_private_key(blobs[obj_id]):
            print("export-public: private key block at commit: %s" % path, file=sys.stderr)
            fail("refusing to export: private key material present at commit", 1)

    symlink_targets = validate_symlinks(included, blobs)

    def sort_key(item):
        return item[0].encode("utf-8", "surrogateescape")

    included.sort(key=sort_key)
    excluded.sort(key=sort_key)
    total_bytes = sum(len(blobs[obj_id]) for _path, _mode, obj_id in included)

    manifest_lines = []
    for path, mode, obj_id in included:
        digest = hashlib.sha256(blobs[obj_id]).hexdigest()
        manifest_lines.append("%s  %s  %s\n" % (digest, mode, path))
    manifest_text = "".join(manifest_lines)

    if args.dry_run:
        print("export-public dry run (tool %s)" % TOOL_VERSION)
        print("source_commit: %s" % commit)
        print("source_commit_date: %s" % commit_date)
        print("manifest_sha256: %s" % manifest_sha)
        print(
            "include_ounpu_integrations: %s"
            % ("true" if policy["options"]["include_ounpu_integrations"] else "false")
        )
        print("included_files: %d" % len(included))
        print("included_bytes: %d" % total_bytes)
        print("excluded_files: %d" % len(excluded))
        if integrations_excluded:
            print(
                "note: integrations/ excluded; documentation referencing "
                "integrations/ is affected"
            )
        if excluded:
            print("excluded:")
            for path, reason in excluded:
                print("  %s: %s" % (path, reason))
        return 0

    out_abs = os.path.abspath(args.out)
    root_real = os.path.realpath(root)
    out_real = os.path.realpath(out_abs)
    if out_real == root_real or out_real.startswith(root_real + os.sep):
        fail("output directory must be outside the source repository")
    if os.path.lexists(out_abs):
        if not os.path.isdir(out_abs):
            fail("output path exists and is not a directory: %s" % args.out)
        if os.listdir(out_abs):
            fail("output directory is not empty: %s" % args.out)
    os.makedirs(out_abs, exist_ok=True)
    created = True
    try:
        for path, mode, obj_id in included:
            dest = os.path.join(out_abs, *path.split("/"))
            parent = os.path.dirname(dest)
            if parent:
                os.makedirs(parent, exist_ok=True)
            if mode == "120000":
                os.symlink(symlink_targets[path], dest)
            else:
                with open(dest, "wb") as fh:
                    fh.write(blobs[obj_id])
                os.chmod(dest, 0o755 if mode == "100755" else 0o644)
        with open(os.path.join(out_abs, "EXPORT-MANIFEST.txt"), "w", encoding="utf-8", newline="\n") as fh:
            fh.write(manifest_text)
        os.chmod(os.path.join(out_abs, "EXPORT-MANIFEST.txt"), 0o644)
        source_text = (
            "source_commit=%s\n"
            "source_commit_date=%s\n"
            "manifest_sha256=%s\n"
            "tool_version=%s\n"
        ) % (commit, commit_date, manifest_sha, TOOL_VERSION)
        with open(os.path.join(out_abs, "EXPORT-SOURCE.txt"), "w", encoding="utf-8", newline="\n") as fh:
            fh.write(source_text)
        os.chmod(os.path.join(out_abs, "EXPORT-SOURCE.txt"), 0o644)
    except BaseException:
        if created:
            shutil.rmtree(out_abs, ignore_errors=True)
        raise

    print(
        "export-public: exported %d files (%d bytes), excluded %d, source %s -> %s"
        % (len(included), total_bytes, len(excluded), commit, args.out)
    )
    if integrations_excluded:
        print(
            "export-public: note: integrations/ excluded; documentation "
            "referencing integrations/ is affected",
            file=sys.stderr,
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
