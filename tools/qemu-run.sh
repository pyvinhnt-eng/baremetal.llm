#!/usr/bin/env bash
# Interactive QEMU virt run of the kernel. Includes ramfb + virtio keyboard and
# tablet devices so later display/input work can use them. Set
# BMLLM_DISK_IMAGE=<raw-image> to opt in to a virtio-blk disk.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "qemu-run: qemu-system-aarch64 not found" >&2
    exit 2
fi

img=$("$root/kernel/mkimage.sh" | tail -n 1)

qemu=(qemu-system-aarch64
    -M virt,gic-version=3
    -cpu cortex-a76
    -smp 4
    -m 2G
    -kernel "$img"
    -serial mon:stdio
    -device ramfb
    -global virtio-mmio.force-legacy=false
    -device virtio-keyboard-device
    -device virtio-tablet-device)

if [ -n "${BMLLM_DISK_IMAGE:-}" ]; then
    if [ ! -f "$BMLLM_DISK_IMAGE" ]; then
        echo "qemu-run: BMLLM_DISK_IMAGE not found: $BMLLM_DISK_IMAGE" >&2
        exit 2
    fi
    qemu+=(-drive "if=none,file=$BMLLM_DISK_IMAGE,format=raw,id=d0"
        -device virtio-blk-device,drive=d0)
fi

exec "${qemu[@]}" "$@"
