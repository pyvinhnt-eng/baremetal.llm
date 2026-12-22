#!/usr/bin/env bash
# baremetal.llm CPU runner: QEMU (EMULATED) or physical alioth plan (PENDING).
# Delegates to tools/bench-harness.sh baremetal. Supports --target qemu|alioth,
# --variant cpu|optimized|scalar, --workload, --out, --dry-run. Physical runs
# only process an owner-captured serial log (--serial-log/--boot-image); this
# script never touches the phone.
set -euo pipefail
exec "$(cd "$(dirname "$0")" && pwd)/bench-harness.sh" baremetal "$@"
