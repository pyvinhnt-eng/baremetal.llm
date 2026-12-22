#!/usr/bin/env bash
# Mocked deployment tests (Phase 23C). Uses fake adb/fastboot scripts on PATH
# and a fake serial port via ALIOTH_PORT_GLOB; never talks to a real phone.
set -uo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/bmllm-deploy-test.XXXXXX")
PTY_PID=""
cleanup() {
  if [ -n "$PTY_PID" ]; then
    kill "$PTY_PID" 2>/dev/null || true
    wait "$PTY_PID" 2>/dev/null || true
  fi
  rm -rf "$tmp"
}
trap cleanup EXIT

mkdir -p "$tmp/bin" "$tmp/ports" "$tmp/logs"
export PATH="$tmp/bin:$PATH"
export FAKE_LOG="$tmp/logs"
export FAKE_BOOTED_MARKER="$tmp/booted"
unset ANDROID_SERIAL ALIOTH_PORT ALIOTH_PORT_GLOB

cat > "$tmp/bin/adb" <<'SH'
#!/usr/bin/env bash
{
  printf 'adb'
  for a in "$@"; do printf ' %s' "$a"; done
  printf '\n'
} >> "$FAKE_LOG/adb.log"
case "${1:-}" in
  devices)
    echo "List of devices attached"
    if [ -f "$FAKE_BOOTED_MARKER" ] && [ "${FAKE_ADB_POST_BOOT_SET:-0}" = "1" ]; then
      serials="${FAKE_ADB_POST_BOOT_SERIALS:-}"
    else
      serials="${FAKE_ADB_SERIALS:-}"
    fi
    for s in $serials; do printf '%s\tdevice\n' "$s"; done
    exit 0
    ;;
esac
# `adb -s SERIAL get-state` prints "device" when SERIAL is visible.
if [ "${1:-}" = "-s" ] && [ "${3:-}" = "get-state" ]; then
  for s in ${FAKE_ADB_SERIALS:-}; do
    if [ "$s" = "$2" ]; then echo device; exit 0; fi
  done
  echo "error: device '$2' not found" >&2
  exit 1
fi
for a in "$@"; do
  if [ "$a" = "getprop" ]; then
    echo "${FAKE_ANDROID_PRODUCT:-alioth}"
    exit 0
  fi
done
exit 0
SH

cat > "$tmp/bin/fastboot" <<'SH'
#!/usr/bin/env bash
{
  printf 'fastboot'
  for a in "$@"; do printf ' %s' "$a"; done
  printf '\n'
} >> "$FAKE_LOG/fastboot.log"
if [ "${1:-}" = "devices" ]; then
  if [ -f "$FAKE_BOOTED_MARKER" ]; then
    serials="${FAKE_FASTBOOT_POST_BOOT_SERIALS:-}"
  else
    serials="${FAKE_FASTBOOT_SERIALS:-}"
  fi
  for s in $serials; do printf '%s\tfastboot\n' "$s"; done
  exit 0
fi
if [ "${1:-}" = "-s" ]; then
  sub="${3:-}"
  var="${4:-}"
else
  sub="${1:-}"
  var="${2:-}"
fi
case "$sub" in
  getvar)
    if [ "$var" = "product" ]; then
      printf 'product: %s\n' "${FAKE_FASTBOOT_PRODUCT:-alioth}" >&2
    else
      printf 'unknownvar: %s\n' "$var" >&2
    fi
    exit 0
    ;;
  boot)
    touch "$FAKE_BOOTED_MARKER"
    echo "Booting OKAY"
    exit 0
    ;;
  *)
    echo "fake fastboot: unexpected command: $sub" >&2
    exit 1
    ;;
esac
SH
chmod +x "$tmp/bin/adb" "$tmp/bin/fastboot"

# Never let a real adb/fastboot be reached: both must resolve to the fakes.
hash -r
fake_adb=$(command -v adb || true)
fake_fastboot=$(command -v fastboot || true)
if [ "$fake_adb" != "$tmp/bin/adb" ] || [ "$fake_fastboot" != "$tmp/bin/fastboot" ]; then
  echo "tests/deploy/run.sh: refusing to run: adb resolves to '${fake_adb:-missing}' and fastboot to '${fake_fastboot:-missing}', expected $tmp/bin/adb and $tmp/bin/fastboot" >&2
  exit 1
fi

# Short timeouts and fake post-boot state so a regression never hangs.
export ALIOTH_RUN_PORT_WAIT_S=1
export ALIOTH_RUN_CAPTURE_S=0
export ALIOTH_PORT_GLOB="$tmp/ports/tty.usbmodem*"
export FAKE_ADB_POST_BOOT_SET=1
export FAKE_ADB_POST_BOOT_SERIALS=FAKE0001

make_image() {
  local path="$1" platform="$2" sha_mode="$3" magic="$4" manifest="${5:-yes}"
  python3 - "$path" "$platform" "$sha_mode" "$magic" "$manifest" <<'PY'
import hashlib, json, sys

path, platform, sha_mode, magic, manifest_mode = sys.argv[1:6]
data = (b"ANDROID!" if magic == "yes" else b"NOTBOOT!") + b"\0" * 2048
with open(path, "wb") as fh:
    fh.write(data)
if manifest_mode == "no":
    sys.exit(0)
digest = hashlib.sha256(data).hexdigest()
if sha_mode == "mismatch":
    digest = "0" * 64
manifest = {
    "schema": "bmllm-alioth-boot-image-manifest-v1",
    "platform": platform,
    "image_sha256": digest,
}
with open(path + ".manifest.json", "w", encoding="utf-8") as fh:
    json.dump(manifest, fh, indent=2, sort_keys=True)
    fh.write("\n")
PY
}

img_ok="$tmp/boot-ok.img"
make_image "$img_ok" alioth ok yes yes
img_bad_magic="$tmp/boot-bad-magic.img"
make_image "$img_bad_magic" alioth ok no yes

pass_count=0
fail_count=0
pass() { echo "PASS  $1"; pass_count=$((pass_count + 1)); }
fail() {
  echo "FAIL  $1"
  if [ -n "${2:-}" ]; then printf '%s\n' "$2" | sed 's/^/      /'; fi
  fail_count=$((fail_count + 1))
}

expect_refuse() {
  local name="$1" want="$2"
  shift 2
  rm -f "$FAKE_BOOTED_MARKER"
  local out rc
  if out=$("$@" 2>&1); then rc=0; else rc=$?; fi
  if [ "$rc" -eq 0 ]; then
    fail "$name" "expected refusal, got exit 0:
$out"
  elif ! printf '%s\n' "$out" | grep -qF -- "$want"; then
    fail "$name" "expected message containing: $want
$out"
  else
    pass "$name"
  fi
}

# Refuses with no serial and no device.
expect_refuse "refuses with no serial and no device" \
  "no --serial or ANDROID_SERIAL set and no device is visible" \
  env FAKE_ADB_SERIALS="" FAKE_FASTBOOT_SERIALS="" \
  "$root/tools/alioth-run.sh" "$img_ok"

# Refuses even with one visible device when no serial is passed.
expect_refuse "refuses with one device visible and no serial" \
  "refusing to auto-pick the only visible device" \
  env FAKE_ADB_SERIALS=FAKE0001 FAKE_FASTBOOT_SERIALS="" \
  "$root/tools/alioth-run.sh" "$img_ok"

# Refuses with two visible devices when no serial is passed.
expect_refuse "refuses with two devices and no serial" \
  "2 devices are visible" \
  env FAKE_ADB_SERIALS="FAKE0001 FAKE0002" FAKE_FASTBOOT_SERIALS="" \
  "$root/tools/alioth-run.sh" "$img_ok"

# Refuses a non-alioth Android product.
expect_refuse "refuses wrong ro.product.device" \
  "Android ro.product.device is 'beryllium'" \
  env FAKE_ADB_SERIALS=FAKE0001 FAKE_FASTBOOT_SERIALS="" FAKE_ANDROID_PRODUCT=beryllium \
  "$root/tools/alioth-run.sh" "$img_ok" --serial FAKE0001

# Refuses a non-alioth fastboot product.
expect_refuse "refuses wrong fastboot product" \
  "fastboot getvar product reported 'beryllium'" \
  env FAKE_ADB_SERIALS="" FAKE_FASTBOOT_SERIALS=FAKE0001 FAKE_FASTBOOT_PRODUCT=beryllium \
  "$root/tools/alioth-run.sh" "$img_ok" --serial FAKE0001

# Image validation refusals (device is visible so a bypass would boot and be caught).
img_no_manifest="$tmp/boot-no-manifest.img"
make_image "$img_no_manifest" alioth ok yes no
expect_refuse "refuses image without manifest" \
  "manifest missing" \
  env FAKE_ADB_SERIALS="" FAKE_FASTBOOT_SERIALS=FAKE0001 \
  "$root/tools/alioth-run.sh" "$img_no_manifest" --serial FAKE0001

img_sha_bad="$tmp/boot-sha-bad.img"
make_image "$img_sha_bad" alioth mismatch yes yes
expect_refuse "refuses manifest sha mismatch" \
  "manifest sha256 mismatch" \
  env FAKE_ADB_SERIALS="" FAKE_FASTBOOT_SERIALS=FAKE0001 \
  "$root/tools/alioth-run.sh" "$img_sha_bad" --serial FAKE0001

img_qemu="$tmp/boot-qemu.img"
make_image "$img_qemu" qemu-virt ok yes yes
expect_refuse "refuses qemu-virt manifest" \
  "manifest platform is 'qemu-virt', expected 'alioth'" \
  env FAKE_ADB_SERIALS="" FAKE_FASTBOOT_SERIALS=FAKE0001 \
  "$root/tools/alioth-run.sh" "$img_qemu" --serial FAKE0001

expect_refuse "refuses file without ANDROID! magic" \
  "missing Android boot magic 'ANDROID!'" \
  env FAKE_ADB_SERIALS="" FAKE_FASTBOOT_SERIALS=FAKE0001 \
  "$root/tools/alioth-run.sh" "$img_bad_magic" --serial FAKE0001

# alioth-dump uses the same device_guard serial resolution and has no default.
expect_refuse "alioth-dump refuses missing serial" \
  "no --serial or ANDROID_SERIAL set and no device is visible" \
  env FAKE_ADB_SERIALS="" FAKE_FASTBOOT_SERIALS="" \
  python3 "$root/tools/alioth-dump.py" "$img_ok" "$tmp/dump-out.img"

# Fake serial port: a pty slave symlinked under the injected glob.
start_fake_port() {
  local link="$tmp/ports/tty.usbmodemFAKE1" ready="$tmp/pty.ready"
  rm -f "$link" "$ready"
  python3 - "$link" "$ready" <<'PY' >/dev/null 2>&1 &
import os, pty, select, sys, time

link, ready = sys.argv[1], sys.argv[2]
master, slave = pty.openpty()
os.symlink(os.ttyname(slave), link)
with open(ready, "w", encoding="utf-8") as fh:
    fh.write("ready")
while True:
    try:
        readable, _, _ = select.select([master], [], [], 0.2)
        if readable:
            os.read(master, 4096)
    except OSError:
        time.sleep(0.05)
PY
  PTY_PID=$!
  local i
  for i in $(seq 1 50); do
    [ -f "$ready" ] && return 0
    sleep 0.1
  done
  echo "fake serial port did not start" >&2
  exit 1
}
start_fake_port

# Happy path: one device, alioth identity, manifest-backed image, fake port.
rm -f "$FAKE_BOOTED_MARKER"
happy_out="$tmp/happy.out"
if env FAKE_ADB_SERIALS="" FAKE_FASTBOOT_SERIALS=FAKE0001 FAKE_FASTBOOT_PRODUCT=alioth \
    "$root/tools/alioth-run.sh" "$img_ok" --serial FAKE0001 >"$happy_out" 2>&1; then
  if grep -qF "phone back in Android" "$happy_out"; then
    pass "happy path returns phone to Android"
  else
    fail "happy path returns phone to Android" "$(cat "$happy_out")"
  fi
else
  fail "happy path exits 0" "$(cat "$happy_out")"
fi

expected_boot="fastboot -s FAKE0001 boot $img_ok"
boot_lines=$(grep -cF -- "$expected_boot" "$FAKE_LOG/fastboot.log" || true)
boot_total=$(grep -cE ' boot ' "$FAKE_LOG/fastboot.log" || true)
if [ "$boot_lines" = "1" ] && [ "$boot_total" = "1" ]; then
  pass "happy path calls fastboot -s <serial> boot <img> exactly once"
else
  fail "happy path calls fastboot -s <serial> boot <img> exactly once" \
    "matching=$boot_lines total_boot=$boot_total
fastboot argv log:
$(cat "$FAKE_LOG/fastboot.log")"
fi

# alioth-dump.py (P231-LE-3): same image and identity gates before any boot.
img_dump="$tmp/boot-dump.img"
python3 - "$img_dump" <<'PY'
import hashlib, json, sys
path = sys.argv[1]
data = b"ANDROID!" + b"\0" * 56 + b"bmllm.stage=2 bmllm.ufs=dump-boot_a" + b"\0" * 2048
open(path, "wb").write(data)
json.dump({"schema": "bmllm-alioth-boot-image-manifest-v1", "platform": "alioth",
           "image_sha256": hashlib.sha256(data).hexdigest()},
          open(path + ".manifest.json", "w", encoding="utf-8"))
PY
boots_before=$(grep -cE ' boot ' "$FAKE_LOG/fastboot.log" || true)
expect_refuse "alioth-dump refuses a non-dump image" \
  "no bmllm.ufs=dump-boot_a|dump-boot_b bootarg" \
  env FAKE_ADB_SERIALS=FAKE0001 FAKE_FASTBOOT_SERIALS="" \
  python3 "$root/tools/alioth-dump.py" "$img_ok" "$tmp/out.img" --serial FAKE0001
expect_refuse "alioth-dump refuses an image without a manifest" \
  "missing or unreadable" \
  env FAKE_ADB_SERIALS=FAKE0001 FAKE_FASTBOOT_SERIALS="" \
  python3 "$root/tools/alioth-dump.py" "$img_no_manifest" "$tmp/out.img" --serial FAKE0001
expect_refuse "alioth-dump refuses wrong ro.product.device" \
  "Android ro.product.device is 'beryllium'" \
  env FAKE_ADB_SERIALS=FAKE0001 FAKE_FASTBOOT_SERIALS="" FAKE_ANDROID_PRODUCT=beryllium \
  python3 "$root/tools/alioth-dump.py" "$img_dump" "$tmp/out.img" --serial FAKE0001
expect_refuse "alioth-dump refuses wrong fastboot product" \
  "fastboot getvar product reported 'beryllium'" \
  env FAKE_ADB_SERIALS="" FAKE_FASTBOOT_SERIALS=FAKE0001 FAKE_FASTBOOT_PRODUCT=beryllium \
  python3 "$root/tools/alioth-dump.py" "$img_dump" "$tmp/out.img" --serial FAKE0001
boots_after=$(grep -cE ' boot ' "$FAKE_LOG/fastboot.log" || true)
if [ "$boots_before" = "$boots_after" ]; then
  pass "alioth-dump refusals never reach fastboot boot"
else
  fail "alioth-dump refusals never reach fastboot boot" "$(cat "$FAKE_LOG/fastboot.log")"
fi

# The image builder refuses stage-2 images without all three failsafes (LE-1).
# Cases that pass the check stop at a later, unrelated refusal instead.
bootimg="$root/tools/alioth-bootimg.sh"
fs_all="bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=300"
expect_refuse "bootimg refuses stage 2 without failsafes" \
  "missing: bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=<seconds>" \
  "$bootimg" --cmdline "bmllm.stage=2 bmllm.mode=infer"
expect_refuse "bootimg refuses stage 2 without the watchdog" \
  "missing: bmllm.wdt=on" \
  "$bootimg" --cmdline "bmllm.stage=2 bmllm.failsafe=reset bmllm.deadline=300"
for bad in 0 000 -5 5m ""; do
  expect_refuse "bootimg refuses deadline '$bad'" \
    "missing: bmllm.deadline=<seconds>" \
    "$bootimg" --cmdline "bmllm.stage=2 bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=$bad"
done
expect_refuse "bootimg uses the first deadline token, like the kernel" \
  "missing: bmllm.deadline=<seconds>" \
  "$bootimg" --cmdline "bmllm.stage=2 bmllm.deadline=0 $fs_all"
expect_refuse "bootimg accepts stage 2 with all failsafes" \
  "--dtb is required" "$bootimg" --cmdline "bmllm.stage=2 $fs_all"
expect_refuse "bootimg accepts stage 1 without failsafes" \
  "--dtb is required" "$bootimg"
expect_refuse "bootimg --no-failsafe warns and continues" \
  "WARNING: --no-failsafe: building without bmllm.failsafe=reset" \
  "$bootimg" --no-failsafe --cmdline "bmllm.stage=2"

# A kernel that always enters stage 2 needs them without a stage bootarg. The
# manifest hash is wrong on purpose, so accepted cases stop at that check.
python3 - "$tmp" <<'PY'
import json, os, struct, sys
tmp = sys.argv[1]
names = b"qcom,msm-id\0qcom,board-id\0"
def prop(off, *cells):
    return struct.pack(">III", 3, 4 * len(cells), off) + struct.pack(f">{len(cells)}I", *cells)
tree = struct.pack(">II", 1, 0) + prop(0, 356, 0x20001) + prop(12, 44, 0) + struct.pack(">II", 2, 9)
off = 40 + 16
total = off + len(tree) + len(names)
header = struct.pack(">10I", 0xD00DFEED, total, off, off + len(tree), 40, 17, 16, 0, len(names), len(tree))
with open(os.path.join(tmp, "fake.dtb"), "wb") as fh:
    fh.write(header + b"\0" * 16 + tree + names)
with open(os.path.join(tmp, "Image"), "wb") as fh:
    fh.write(b"\0" * 0x38 + b"ARM\x64" + b"\0" * 64)
with open(os.path.join(tmp, "Image.manifest.json"), "w") as fh:
    json.dump({"platform": "alioth", "cargo_features": ["alioth-stage2"], "image_sha256": "0"}, fh)
PY
expect_refuse "bootimg refuses an always-stage-2 kernel without failsafes" \
  "built with alioth-stage2, which always enters stage 2" \
  "$bootimg" --dtb "$tmp/fake.dtb" --image "$tmp/Image"
expect_refuse "bootimg accepts an always-stage-2 kernel with failsafes" \
  "kernel manifest sha256 mismatch" \
  "$bootimg" --dtb "$tmp/fake.dtb" --image "$tmp/Image" --cmdline "$fs_all"

# Assert on recorded argv: no destructive fastboot subcommands anywhere.
destructive_re='(^|[[:space:]])(flash|erase|format|update|oem|flashing|set-active|set_active)([[:space:]]|$)'
if grep -qE "$destructive_re" "$FAKE_LOG/fastboot.log"; then
  fail "fake fastboot argv has no destructive subcommand" "$(cat "$FAKE_LOG/fastboot.log")"
else
  pass "fake fastboot argv has no destructive subcommand"
fi

if grep -qE '(^|[[:space:]])dd([[:space:]]|$)' "$FAKE_LOG/fastboot.log" "$FAKE_LOG/adb.log"; then
  fail "fake adb/fastboot argv has no dd command"
else
  pass "fake adb/fastboot argv has no dd command"
fi

if [ "$fail_count" -eq 0 ]; then
  echo "tests/deploy/run.sh: $pass_count passed"
  exit 0
fi
echo "tests/deploy/run.sh: $fail_count failed, $pass_count passed"
exit 1
