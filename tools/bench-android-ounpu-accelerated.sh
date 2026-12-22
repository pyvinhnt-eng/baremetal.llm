#!/usr/bin/env bash
# Shortcut: Android OpenUnifiedNPU accelerated runner (PENDING device window;
# records unavailable with reason when no /dev/fastrpc* DSP node exists).
set -euo pipefail
exec "$(cd "$(dirname "$0")" && pwd)/bench-harness.sh" android-ounpu --mode accelerated "$@"
