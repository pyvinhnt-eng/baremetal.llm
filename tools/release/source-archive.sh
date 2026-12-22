#!/usr/bin/env bash
# Build the deterministic source tarball for a commit, omitting every path
# matched by the [[exclude]] entries of tools/release/public-manifest.toml.
#
# Usage: tools/release/source-archive.sh \
#          --root <repo> --commit <sha> --version <version> --out <file> \
#          [--manifest <public-manifest.toml>]
set -euo pipefail

usage() {
    echo "usage: $0 --root <repo> --commit <sha> --version <version> --out <file> [--manifest <file>]" >&2
}

ROOT=""
COMMIT=""
VERSION=""
OUT=""
MANIFEST=""
while [ "$#" -gt 0 ]; do
    case "$1" in
        --root)
            [ "$#" -ge 2 ] || { usage; exit 2; }
            ROOT="$2"; shift 2 ;;
        --root=*) ROOT="${1#*=}"; shift ;;
        --commit)
            [ "$#" -ge 2 ] || { usage; exit 2; }
            COMMIT="$2"; shift 2 ;;
        --commit=*) COMMIT="${1#*=}"; shift ;;
        --version)
            [ "$#" -ge 2 ] || { usage; exit 2; }
            VERSION="$2"; shift 2 ;;
        --version=*) VERSION="${1#*=}"; shift ;;
        --out)
            [ "$#" -ge 2 ] || { usage; exit 2; }
            OUT="$2"; shift 2 ;;
        --out=*) OUT="${1#*=}"; shift ;;
        --manifest)
            [ "$#" -ge 2 ] || { usage; exit 2; }
            MANIFEST="$2"; shift 2 ;;
        --manifest=*) MANIFEST="${1#*=}"; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "source-archive.sh: unknown argument: $1" >&2; usage; exit 2 ;;
    esac
done

if [ -z "$ROOT" ] || [ -z "$COMMIT" ] || [ -z "$VERSION" ] || [ -z "$OUT" ]; then
    usage
    exit 2
fi
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [ -z "$MANIFEST" ]; then
    MANIFEST="$ROOT/tools/release/public-manifest.toml"
fi
if [ ! -f "$MANIFEST" ]; then
    echo "source-archive.sh: manifest not found: $MANIFEST" >&2
    exit 1
fi

export LC_ALL=C
PATHS="$OUT.pathspecs.$$"
trap 'rm -f "$PATHS"' EXIT

# Translate export_policy.py manifest patterns into git archive pathspecs.
python3 - "$SCRIPT_DIR" "$MANIFEST" > "$PATHS" <<'PY'
import os
import sys

sys.path.insert(0, sys.argv[1])
from export_policy import PolicyError, parse_manifest

try:
    policy = parse_manifest(sys.argv[2])
except PolicyError as exc:
    sys.exit("source-archive.sh: invalid manifest: %s" % exc)


def pathspecs(pattern):
    pat = pattern.strip()
    if not pat:
        return []
    specs = []
    if pat.startswith("**/"):
        specs.append(":(exclude,glob)" + pat)
        specs.append(":(exclude,glob)" + pat[3:])
        return specs
    if pat.endswith("/**"):
        base = pat[:-3]
        specs.append(":(exclude,glob)" + pat)
        specs.append(":(exclude,glob)" + base)
        if "/" not in base:
            specs.append(":(exclude,glob)**/" + base + "/**")
            specs.append(":(exclude,glob)**/" + base)
        return specs
    if pat.endswith("/"):
        base = pat.rstrip("/")
        specs.append(":(exclude,glob)" + base)
        specs.append(":(exclude,glob)" + base + "/**")
        if "/" not in base:
            specs.append(":(exclude,glob)**/" + base)
            specs.append(":(exclude,glob)**/" + base + "/**")
        return specs
    if "/" not in pat:
        specs.append(":(exclude,glob)" + pat)
        specs.append(":(exclude,glob)**/" + pat)
    else:
        specs.append(":(exclude,glob)" + pat)
    return specs


seen = set()
for rule in policy["excludes"]:
    for spec in pathspecs(rule["pattern"]):
        if spec not in seen:
            seen.add(spec)
            print(spec)
PY

SPECS=()
while IFS= read -r spec; do
    [ -n "$spec" ] && SPECS+=("$spec")
done < "$PATHS"

PREFIX="baremetal.llm-${VERSION}/"
if [ "${#SPECS[@]}" -gt 0 ]; then
    git -C "$ROOT" archive --format=tar --prefix="$PREFIX" "$COMMIT" -- "${SPECS[@]}" \
        | gzip -n > "$OUT"
else
    git -C "$ROOT" archive --format=tar --prefix="$PREFIX" "$COMMIT" \
        | gzip -n > "$OUT"
fi
