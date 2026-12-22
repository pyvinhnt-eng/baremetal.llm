#!/usr/bin/env bash
# Build the OUNPU-enabled bare-metal kernel variant image (aarch64-unknown-none)
# from the excluded integrations/ounpu-kernel workspace. Extra arguments are
# passed to cargo (for example --features embed-model).
set -euo pipefail

script_dir=$(cd "$(dirname "$0")" && pwd)
cd "$script_dir"

cargo build --release --target aarch64-unknown-none --features kernel-image "$@"

sysroot=$(rustc --print sysroot)
host=$(rustc -vV | awk '/^host:/{print $2}')
objcopy="$sysroot/lib/rustlib/$host/bin/llvm-objcopy"
if [ ! -x "$objcopy" ]; then
    objcopy="$sysroot/lib/rustlib/$host/bin/rust-objcopy"
fi
if [ ! -x "$objcopy" ]; then
    objcopy=$(command -v llvm-objcopy || command -v aarch64-elf-objcopy || true)
fi
if [ -z "${objcopy:-}" ] || [ ! -x "$objcopy" ]; then
    echo "mkimage-variant: llvm-objcopy/rust-objcopy not found (install rustup component llvm-tools)" >&2
    exit 1
fi

elf="target/aarch64-unknown-none/release/bmllm-kernel-ounpu"
img="target/aarch64-unknown-none/release/bmllm-kernel-ounpu.img"
"$objcopy" -O binary "$elf" "$img"
printf '%s\n' "$script_dir/$img"
