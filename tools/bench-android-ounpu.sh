#!/usr/bin/env bash
# Android OpenUnifiedNPU runner (CPU or accelerated; PENDING device window).
# --mode cpu|accelerated (default cpu). Accelerated mode probes for a FastRPC
# DSP node; if unavailable it writes a schema-valid record with failure
# "unavailable: <reason>" and no runs. Use --dry-run offline for exact commands.
set -euo pipefail
exec "$(cd "$(dirname "$0")" && pwd)/bench-harness.sh" android-ounpu "$@"
