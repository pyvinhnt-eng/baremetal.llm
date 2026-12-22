#!/usr/bin/env bash
# End-to-end QEMU virtio-blk + FAT32 disk test: create a disposable FAT32 raw
# image, boot with `bmllm.disk=selftest` (mount, list, write_atomic, read back),
# then reboot QEMU with the same image using `bmllm.disk=verify` to prove the
# file persisted. EMULATED evidence; never touches a physical disk.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "qemu-disk: qemu-system-aarch64 not found" >&2
    exit 2
fi

image="${BMLLM_DISK_IMAGE:-target/disks/qemu-disk-selftest.raw}"
case "$image" in
    target/*) mkdir -p "$(dirname "$image")" ;;
esac
rm -f "$image"
tools/mkdisk.sh "$image" --size-mib 40 >/dev/null

img=$("$root/kernel/mkimage.sh" | tail -n 1)
timelimit="${BMLLM_QEMU_TIMEOUT:-90}"
log1="target/qemu-disk-selftest.log"
log2="target/qemu-disk-verify.log"
mkdir -p target

run_qemu() {
    local action="$1" log="$2"
    local qemu=(qemu-system-aarch64 -M virt,gic-version=3 -cpu cortex-a76
        -smp 4 -m 2G -nographic -kernel "$img"
        -global virtio-mmio.force-legacy=false
        -drive "if=none,file=$image,format=raw,id=d0"
        -device virtio-blk-device,drive=d0
        -append "bmllm.disk=$action")
    local rc=0
    set +e
    if command -v timeout >/dev/null 2>&1; then
        timeout "$timelimit" "${qemu[@]}" </dev/null >"$log" 2>&1
        rc=$?
    else
        python3 - "$log" "$timelimit" "${qemu[@]}" <<'PY'
import subprocess, sys
log_path, timeout, cmd = sys.argv[1], float(sys.argv[2]), sys.argv[3:]
try:
    r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, timeout=timeout)
    open(log_path, "wb").write(r.stdout + r.stderr)
    sys.exit(r.returncode)
except subprocess.TimeoutExpired as e:
    open(log_path, "wb").write((e.stdout or b"") + (e.stderr or b""))
    sys.exit(124)
PY
        rc=$?
    fi
    set -e
    return "$rc"
}

rc=0
run_qemu selftest "$log1" || rc=$?
if [ "$rc" -ne 0 ] || ! grep -q "BMLLM: DISK SELFTEST PASS" "$log1"; then
    echo "qemu-disk: FAIL (selftest qemu exit $rc)" >&2
    tail -n 40 "$log1" >&2 || true
    exit 1
fi

rc=0
run_qemu verify "$log2" || rc=$?
if [ "$rc" -ne 0 ] || ! grep -q "BMLLM: DISK VERIFY PASS" "$log2"; then
    echo "qemu-disk: FAIL (verify after reboot qemu exit $rc)" >&2
    tail -n 40 "$log2" >&2 || true
    exit 1
fi

echo "qemu-disk: PASS (selftest + persisted file verified after QEMU reboot)"
