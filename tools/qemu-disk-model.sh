#!/usr/bin/env bash
# Phase 17 acceptance: QEMU loads a GGUF from a FAT32 virtio-blk disk image
# (not the embedded blob), verifies its SHA-256 sidecar, and produces the same
# greedy tokens as the llama.cpp reference vector.
#
# The kernel embeds stories15M as its fallback; the disk carries SmolLM2-135M
# Q4_0. Selecting it with `bmllm.model=` and matching the SmolLM2 vector proves
# the model came from disk and that no rebuild was needed to switch models.
#
# usage: tools/qemu-disk-model.sh   (EMULATED; needs qemu-system-aarch64)
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
command -v qemu-system-aarch64 >/dev/null || { echo "SKIP: qemu-system-aarch64 not found"; exit 0; }
disk_model="models/smollm2-135m-q4_0.gguf"
vector="tests/vectors/smollm2-135m-q4_0.json"
[ -f "$disk_model" ] || { echo "SKIP: $disk_model missing (run tools/models/fetch.sh)"; exit 0; }

work="$root/target/qemu-disk-model"
mkdir -p "$work"
sha="$work/model.gguf.sha256"
if command -v sha256sum >/dev/null; then sum=$(sha256sum "$disk_model" | awk '{print $1}'); else sum=$(shasum -a 256 "$disk_model" | awk '{print $1}'); fi
printf '%s  smollm2.gguf\n' "$sum" > "$sha"
image="$work/disk.raw"
rm -f "$image"
tools/mkdisk.sh "$image" --size-mib 128 \
  --add "$disk_model" models/smollm2.gguf \
  --add "$sha" models/smollm2.gguf.sha256 >/dev/null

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
if ! grep -a -q "MODEL_SOURCE file path=models/smollm2.gguf .*integrity=verified" "$log"; then
  echo "FAIL: model was not loaded and verified from disk (see $log)"
  grep -a "MODEL_SOURCE" "$log" || true
  exit 1
fi
grep -a "MODEL_SOURCE" "$log"
python3 tools/check-token-parity.py "$log" "$vector"

# Negative case (S17-04/S17-06): a corrupt .sha256 sidecar must refuse the
# requested disk model, not fall back to embedded, and generate no tokens.
bad_dir="$work/bad"
mkdir -p "$bad_dir"
printf 'not-a-valid-sha256-line\n' > "$bad_dir/model.gguf.sha256"
bad_image="$work/disk-bad.raw"
rm -f "$bad_image"
tools/mkdisk.sh "$bad_image" --size-mib 128 \
  --add "$disk_model" models/smollm2.gguf \
  --add "$bad_dir/model.gguf.sha256" models/smollm2.gguf.sha256 >/dev/null
log_bad="$work/qemu-bad.log"
run_qemu "$log_bad" "${BMLLM_QEMU_NEG_TIMEOUT:-60}" "$bad_image" "$args"
if ! grep -a -q "MODEL_SOURCE refused path=models/smollm2.gguf reason=malformed .sha256 sidecar" "$log_bad"; then
  echo "FAIL: corrupt sidecar did not refuse the disk model (see $log_bad)"
  grep -a "MODEL_SOURCE" "$log_bad" || true
  exit 1
fi
if grep -a -q "MODEL_SOURCE embedded" "$log_bad"; then
  echo "FAIL: refused disk model fell back to the embedded model (see $log_bad)"
  exit 1
fi
if grep -a -q "BMLLM: TEXT \|BMLLM: TOKENS \|BMLLM: INFER PASS" "$log_bad"; then
  echo "FAIL: refused disk model generated tokens (see $log_bad)"
  exit 1
fi
grep -a "MODEL_SOURCE refused" "$log_bad"
echo "qemu-disk-model: PASS (disk model verified + corrupt-sidecar refusal)"
