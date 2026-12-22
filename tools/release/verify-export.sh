#!/usr/bin/env bash
# Verify a clean public export directory against its manifest and policies.
# Usage: tools/release/verify-export.sh [--trusted-root <dir>] \
#            [--allow-missing-scanners] <dir>
# The policy manifest, allowlist, doc-link checker and scanner scripts are read
# from the trusted repository root, never from inside <dir>. The default
# trusted root is the repository containing this script; --trusted-root
# overrides it. If gitleaks or trufflehog is missing, verification prints
# "BLOCKED: <tool> not installed" and exits non-zero unless
# --allow-missing-scanners is passed, which prints a WARNING and continues.
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec python3 "$SCRIPT_DIR/verify_impl.py" "$@"
