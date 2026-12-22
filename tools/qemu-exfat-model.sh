#!/usr/bin/env bash
# Phase 18 acceptance: QEMU loads a GGUF from an exFAT virtio-blk disk image,
# auto-detects the filesystem as exfat through fs-mount, verifies its SHA-256
# sidecar, and produces the same greedy tokens as the llama.cpp reference
# vector — mirroring tools/qemu-disk-model.sh on an exFAT disk.
#
# usage: tools/qemu-exfat-model.sh   (EMULATED; needs qemu-system-aarch64)
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
command -v qemu-system-aarch64 >/dev/null || { echo "SKIP: qemu-system-aarch64 not found"; exit 0; }
disk_model="models/smollm2-135m-q4_0.gguf"
vector="tests/vectors/smollm2-135m-q4_0.json"
[ -f "$disk_model" ] || { echo "SKIP: $disk_model missing (run tools/models/fetch.sh)"; exit 0; }

work="$root/target/qemu-exfat-model"
rm -rf "$work"
mkdir -p "$work"
sha="$work/model.gguf.sha256"
if command -v sha256sum >/dev/null; then sum=$(sha256sum "$disk_model" | awk '{print $1}'); else sum=$(shasum -a 256 "$disk_model" | awk '{print $1}'); fi
printf '%s  models/smollm2.gguf\n' "$sum" > "$sha"
image="$work/disk-exfat.raw"

# mkdisk exFAT mode (worker A, phase18). Older trees without --fs exfat skip.
mkdisk_help=$(tools/mkdisk.sh --help 2>&1 || true)
if ! printf '%s\n' "$mkdisk_help" | grep -q -- "--fs"; then
  echo "SKIP: mkdisk has no exFAT mode yet"
  exit 0
fi
if ! tools/mkdisk.sh "$image" --fs exfat --size-mib 160 \
  --add "$disk_model" models/smollm2.gguf \
  --add "$sha" models/smollm2.gguf.sha256 >/dev/null 2>"$work/mkdisk.err"; then
  if grep -q -i "unknown option\|--fs" "$work/mkdisk.err"; then
    echo "SKIP: mkdisk has no exFAT mode yet ($(head -n1 "$work/mkdisk.err"))"
    exit 0
  fi
  echo "FAIL: mkdisk exFAT image build failed:" >&2
  cat "$work/mkdisk.err" >&2
  exit 1
fi

export BMLLM_MODEL_PATH="${BMLLM_EMBED_MODEL:-models/stories15M-q4_0.gguf}"
img=$(kernel/mkimage.sh --features embed-model | tail -n 1)
log="$work/qemu.log"

run_qemu() {
  local log="$1" timeout="$2" disk="$3" args="$4"
  set +e
  python3 - "$log" "$timeout" qemu-system-aarch64 -M virt,gic-version=3 \
    -cpu cortex-a76 -smp 4 -m 2G -nographic -kernel "$img" -append "$args" \
    -global virtio-mmio.force-legacy=false \
    -drive "if=none,file=$disk,format=raw,id=d0" -device virtio-blk-device,drive=d0 <<'PY'
import subprocess, sys
log_path, timeout, cmd = sys.argv[1], float(sys.argv[2]), sys.argv[3:]
try:
    r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, timeout=timeout)
    open(log_path, "wb").write(r.stdout + r.stderr)
except subprocess.TimeoutExpired as e:
    open(log_path, "wb").write((e.stdout or b"") + (e.stderr or b""))
PY
  set -e
}

args="bmllm.mode=infer bmllm.thermal=allow-nosensor bmllm.prompt=fox bmllm.model=models/smollm2.gguf"
run_qemu "$log" "${BMLLM_QEMU_TIMEOUT:-900}" "$image" "$args"
if ! grep -a -q "BMLLM: STORAGE fs=exfat source=virtio-blk read_only=true" "$log"; then
  echo "FAIL: exFAT disk was not auto-detected/mounted read-only (see $log)"
  grep -a "STORAGE\|MODEL_SOURCE" "$log" || true
  exit 1
fi
if ! grep -a -q "MODEL_SOURCE file path=models/smollm2.gguf .*integrity=verified" "$log"; then
  echo "FAIL: model was not loaded and verified from the exFAT disk (see $log)"
  grep -a "STORAGE\|MODEL_SOURCE" "$log" || true
  exit 1
fi
grep -a "STORAGE\|MODEL_SOURCE" "$log"
python3 tools/check-token-parity.py "$log" "$vector"
echo "qemu-exfat-model: PASS (exFAT auto-detected, model verified and token parity matched)"
