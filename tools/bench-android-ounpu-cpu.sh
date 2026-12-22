#!/usr/bin/env bash
# Shortcut: Android OpenUnifiedNPU CPU runner (PENDING device window).
set -euo pipefail
exec "$(cd "$(dirname "$0")" && pwd)/bench-harness.sh" android-ounpu --mode cpu "$@"
