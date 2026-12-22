#!/usr/bin/env python3
"""Fail if a source tarball contains paths excluded by public-manifest.toml.

Usage: check-source-tarball.py <tarball> --manifest <file> --prefix <prefix>
"""
import os
import sys
import tarfile

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
if SCRIPT_DIR not in sys.path:
    sys.path.insert(0, SCRIPT_DIR)

from export_policy import PolicyError, match_pattern, parse_manifest  # noqa: E402


def main(argv):
    args = list(argv[1:])
    tarball = None
    manifest = None
    prefix = None
    i = 0
    while i < len(args):
        arg = args[i]
        if arg == "--manifest" and i + 1 < len(args):
            manifest = args[i + 1]
            i += 2
        elif arg.startswith("--manifest="):
            manifest = arg.split("=", 1)[1]
            i += 1
        elif arg == "--prefix" and i + 1 < len(args):
            prefix = args[i + 1]
            i += 2
        elif arg.startswith("--prefix="):
            prefix = arg.split("=", 1)[1]
            i += 1
        elif tarball is None:
            tarball = arg
            i += 1
        else:
            sys.exit("check-source-tarball.py: unexpected argument: %s" % arg)
    if not tarball or not manifest or not prefix:
        sys.exit(
            "usage: check-source-tarball.py <tarball> --manifest <file> --prefix <prefix>"
        )

    try:
        policy = parse_manifest(manifest)
    except PolicyError as exc:
        print("check-source-tarball.py: invalid manifest: %s" % exc, file=sys.stderr)
        return 2

    prefix = prefix.strip("/")
    violations = []
    try:
        with tarfile.open(tarball, "r:gz") as tf:
            for member in tf:
                name = member.name.lstrip("./")
                if not name.startswith(prefix + "/"):
                    continue
                rel = name[len(prefix) + 1 :].strip("/")
                if not rel:
                    continue
                for rule in policy["excludes"]:
                    if match_pattern(rel, rule["pattern"]):
                        violations.append((rel, rule["pattern"]))
                        break
    except (OSError, tarfile.TarError) as exc:
        print("check-source-tarball.py: cannot read %s: %s" % (tarball, exc), file=sys.stderr)
        return 2

    if violations:
        for rel, pattern in violations[:20]:
            print(
                "excluded path in source tarball: %s (matches manifest pattern %s)"
                % (rel, pattern),
                file=sys.stderr,
            )
        if len(violations) > 20:
            print("... and %d more" % (len(violations) - 20), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
