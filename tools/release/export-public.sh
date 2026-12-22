#!/usr/bin/env bash
# Export a clean public snapshot of a chosen commit from the current git repo.
# Usage: tools/release/export-public.sh --commit <sha> --out <dir> [--manifest <file>] [--dry-run]
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec python3 "$SCRIPT_DIR/export_impl.py" "$@"
