#!/usr/bin/env bash
# Non-interactive QEMU boot smoke test: builds the Image, boots it with
# -nographic, enforces a 60 s timeout and requires "BMLLM: SELFTEST PASS".
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "qemu-smoke: qemu-system-aarch64 not found" >&2
    exit 2
fi

img=$("$root/kernel/mkimage.sh" | tail -n 1)
log=$(mktemp "${TMPDIR:-/tmp}/bmllm-qemu-smoke.XXXXXX")
trap 'rm -f "$log"' EXIT

qemu=(qemu-system-aarch64 -M virt,gic-version=3 -cpu cortex-a76 -smp 4 -m 2G
    -nographic -kernel "$img")
if [ -n "${BMLLM_DISK_IMAGE:-}" ]; then
    if [ ! -f "$BMLLM_DISK_IMAGE" ]; then
        echo "qemu-smoke: BMLLM_DISK_IMAGE not found: $BMLLM_DISK_IMAGE" >&2
        exit 2
    fi
    qemu+=(-global virtio-mmio.force-legacy=false
        -drive "if=none,file=$BMLLM_DISK_IMAGE,format=raw,id=d0"
        -device virtio-blk-device,drive=d0)
fi

set +e
if command -v timeout >/dev/null 2>&1; then
    timeout 60 "${qemu[@]}" </dev/null >"$log" 2>&1
    rc=$?
else
    python3 - "$log" "${qemu[@]}" <<'PY'
import subprocess, sys
log_path, cmd = sys.argv[1], sys.argv[2:]
try:
    r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, timeout=60)
    open(log_path, "wb").write(r.stdout + r.stderr)
    sys.exit(r.returncode)
except subprocess.TimeoutExpired as e:
    open(log_path, "wb").write((e.stdout or b"") + (e.stderr or b""))
    sys.exit(124)
PY
    rc=$?
fi
set -e

if [ "$rc" -eq 0 ] && grep -q "BMLLM: SELFTEST PASS" "$log"; then
    echo "qemu-smoke: PASS"
    exit 0
fi

echo "qemu-smoke: FAIL (qemu exit $rc)" >&2
cat "$log" >&2
exit 1
