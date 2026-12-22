#!/usr/bin/env bash
# Hosted bmllm benchmark runner (HOST TESTED only; never a hardware claim).
# Delegates to tools/bench-harness.sh host; supports --workload, --variant
# cpu|optimized|scalar, --out, --campaign, --dry-run.
set -euo pipefail
exec "$(cd "$(dirname "$0")" && pwd)/bench-harness.sh" host "$@"
