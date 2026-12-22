#!/usr/bin/env bash
# Hands-free alioth test run: RAM-boot an image, capture its USB serial
# console, and return the phone to Android, with no button presses.
#
#   tools/alioth-run.sh IMG [--hold] [--log FILE] [--serial SERIALNO]
#                              [--port /dev/tty.usbmodemXXX]
#                              [--allow-unmanifested-image]
#
# 1. Reaches fastboot from any state: a holding bare-metal kernel (sends
#    `reboot` over the USB serial console), Android (`adb reboot bootloader`)
#    or fastboot already.
# 2. `fastboot boot IMG` (RAM only; never flashes anything).
# 3. Logs the CDC-ACM console until the kernel reaches its final hold, the
#    port disappears (reset/failsafe), or 180 s pass.
# 4. Unless --hold: sends `reboot` if the kernel is holding, then waits for
#    the phone to come back (Android or fastboot) and reports it.
#
# Safety (Phase 23C): there is no built-in serial default. Pass --serial or
# set ANDROID_SERIAL; if neither is set the tool refuses even when exactly one
# device is visible. The device must report ro.product.device=alioth (or the
# documented aliothin alias) in Android and product=alioth in fastboot before
# any reboot or boot. IMG must carry the ANDROID! boot magic and a
# `<IMG>.manifest.json` whose sha256 matches and whose platform is alioth.
# The USB serial port comes from --port or ALIOTH_PORT; without either, more
# than one matching port is refused (ALIOTH_PORT_GLOB overrides the glob).
#
# For unattended runs build IMG with the failsafe bootargs, e.g.
#   tools/alioth-bootimg.sh --dtb target/alioth/alioth.dtb --cmdline \
#     'bmllm.stage=2 bmllm.mode=infer bmllm.usb=acm bmllm.smmu=usb-bypass
#      bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=300'
# so panics, hangs and stuck loops also end in a reset (docs/deployment.md).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)

IMG=""; HOLD=0; LOG=""; SERIAL="${ANDROID_SERIAL:-}"; PORT="${ALIOTH_PORT:-}"
ALLOW_UNMANIFESTED=0
while [ $# -gt 0 ]; do
  case "$1" in
    --hold) HOLD=1 ;;
    --log) [ $# -ge 2 ] || { echo "alioth-run: --log needs a path" >&2; exit 2; }; LOG="$2"; shift ;;
    --serial) [ $# -ge 2 ] || { echo "alioth-run: --serial needs a value" >&2; exit 2; }; SERIAL="$2"; shift ;;
    --port) [ $# -ge 2 ] || { echo "alioth-run: --port needs a path" >&2; exit 2; }; PORT="$2"; shift ;;
    --allow-unmanifested-image) ALLOW_UNMANIFESTED=1 ;;
    -h|--help)
      echo "usage: $0 IMG [--hold] [--log FILE] [--serial SERIALNO] [--port /dev/tty.usbmodemXXX] [--allow-unmanifested-image]"
      exit 0
      ;;
    -*) echo "unknown option $1" >&2; exit 2 ;;
    *) IMG="$1" ;;
  esac
  shift
done
[ -n "$IMG" ] && [ -f "$IMG" ] || {
  echo "usage: $0 IMG [--hold] [--log FILE] [--serial SERIALNO] [--port /dev/tty.usbmodemXXX] [--allow-unmanifested-image]" >&2
  exit 2
}
LOG="${LOG:-target/alioth/run-$(date +%Y%m%d-%H%M%S).log}"
mkdir -p "$(dirname "$LOG")"

# Refuse before touching the device if the image is not a manifest-backed
# alioth boot image (or, with --allow-unmanifested-image, not visibly alioth).
python3 - "$IMG" "$ALLOW_UNMANIFESTED" <<'PY'
import hashlib, json, os, struct, sys, zlib

img_path, allow = sys.argv[1], sys.argv[2] == "1"
with open(img_path, "rb") as fh:
    data = fh.read()
if data[:8] != b"ANDROID!":
    raise SystemExit(
        f"alioth-run: refusing image {img_path}: missing Android boot magic 'ANDROID!' "
        "(not a boot image; build with tools/alioth-bootimg.sh)"
    )

def payload_markers(raw):
    """Return (alioth_marker, qemu_marker, has_alioth_platform) from a boot image."""
    alioth = b"BMLLM_VARIANT:alioth" in raw
    qemu = b"BMLLM_VARIANT:qemu-virt" in raw
    platform = b"BMLLM: cpufreq summary" in raw
    # Boot header v1: kernel_size at offset 8, page_size at offset 36.
    try:
        if len(raw) >= 44:
            kernel_size = struct.unpack_from("<I", raw, 8)[0]
            page_size = struct.unpack_from("<I", raw, 36)[0]
            if kernel_size and page_size and len(raw) >= page_size + kernel_size:
                payload = raw[page_size:page_size + kernel_size]
                if payload[:2] == b"\x1f\x8b":
                    dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
                    kernel = dec.decompress(payload)
                    alioth = alioth or b"BMLLM_VARIANT:alioth" in kernel
                    qemu = qemu or b"BMLLM_VARIANT:qemu-virt" in kernel
                    platform = platform or b"BMLLM: cpufreq summary" in kernel
    except Exception:
        pass
    return alioth, qemu, platform

ah, qm, plat = payload_markers(data)
manifest_path = img_path + ".manifest.json"
manifest = None
if os.path.isfile(manifest_path):
    try:
        with open(manifest_path, "r", encoding="utf-8") as fh:
            manifest = json.load(fh)
    except (OSError, json.JSONDecodeError) as exc:
        raise SystemExit(f"alioth-run: refusing image {img_path}: unreadable manifest {manifest_path}: {exc}")
    actual = hashlib.sha256(data).hexdigest()
    if manifest.get("image_sha256") != actual:
        raise SystemExit(
            f"alioth-run: refusing image {img_path}: manifest sha256 mismatch "
            f"(manifest {manifest.get('image_sha256')}, file {actual}). Rebuild or re-copy both files."
        )
    if manifest.get("platform") != "alioth":
        raise SystemExit(
            f"alioth-run: refusing image {img_path}: manifest platform is "
            f"{manifest.get('platform')!r}, expected 'alioth'. Do not boot a QEMU/other image on the phone."
        )
    if qm:
        raise SystemExit(
            f"alioth-run: refusing image {img_path}: embedded QEMU variant marker contradicts the alioth manifest."
        )
else:
    if not allow:
        raise SystemExit(
            f"alioth-run: refusing image {img_path}: manifest missing ({manifest_path}). "
            "Build with tools/alioth-bootimg.sh, or pass --allow-unmanifested-image for an old image "
            "(warns; still checks boot magic and visible variant markers)."
        )
    print(f"alioth-run: WARNING: {img_path} has no manifest; --allow-unmanifested-image set. "
          "Only the boot magic and embedded variant markers can be checked.", file=sys.stderr)
    if qm:
        raise SystemExit(f"alioth-run: refusing image {img_path}: embedded QEMU variant marker.")
    if not (ah or plat):
        raise SystemExit(
            f"alioth-run: refusing image {img_path}: cannot confirm it is an alioth kernel "
            "(no alioth variant marker or alioth platform code visible, manifest missing)."
        )
    if not ah:
        print(f"alioth-run: WARNING: {img_path} lacks the new embedded alioth variant marker; "
              "accepting old image only because alioth platform code is present.", file=sys.stderr)
PY

# Device selection: explicit --serial or ANDROID_SERIAL only; one visible
# device is still refused with instructions (never auto-picked).
SERIAL=$(python3 "$root/tools/device_guard.py" resolve-serial --tool alioth-run --explicit "$SERIAL")
[ -n "$SERIAL" ] || { echo "alioth-run: FAIL: empty serial" >&2; exit 2; }

ts() { date -u +%T; }
in_fastboot() { fastboot devices 2>/dev/null | awk -v s="$SERIAL" '$1 == s {found=1} END{exit !found}'; }
in_android() { adb devices 2>/dev/null | awk -v s="$SERIAL" '$1 == s && $2 == "device" {found=1} END{exit !found}'; }

verify_android_identity() {
  python3 "$root/tools/device_guard.py" check-android --tool alioth-run --serial "$SERIAL"
}
verify_fastboot_identity() {
  python3 "$root/tools/device_guard.py" check-fastboot --tool alioth-run --serial "$SERIAL"
}

PORT_GLOB="${ALIOTH_PORT_GLOB:-/dev/tty.usbmodem*}"
LAST_PORT=""
list_ports() { compgen -G "$PORT_GLOB" || true; }

# Sets global P to the selected port, or empty if none is present. Refuses
# when the glob matches more than one port and no explicit port was given.
port() {
  P=""
  if [ -n "$PORT" ]; then
    if [ -e "$PORT" ]; then P="$PORT"; fi
  else
    local ports=()
    while IFS= read -r line; do
      [ -n "$line" ] && ports+=("$line")
    done < <(list_ports)
    if [ "${#ports[@]}" -gt 1 ]; then
      echo "$(ts) FAIL: refusing to pick one of ${#ports[@]} USB serial ports (${ports[*]}); pass --port <path> or set ALIOTH_PORT" >&2
      exit 1
    fi
    if [ "${#ports[@]}" -eq 1 ]; then P="${ports[0]}"; fi
  fi
  if [ -n "$P" ] && [ "$P" != "$LAST_PORT" ]; then
    if [ -n "$PORT" ]; then
      echo "$(ts) using serial port $P (explicit)"
    else
      echo "$(ts) using serial port $P (only match for $PORT_GLOB)"
    fi
    LAST_PORT="$P"
  fi
}

# Refuse ambiguous serial ports up front, before any reboot/boot.
if [ -z "$PORT" ]; then
  _initial_ports=()
  while IFS= read -r line; do
    [ -n "$line" ] && _initial_ports+=("$line")
  done < <(list_ports)
  if [ "${#_initial_ports[@]}" -gt 1 ]; then
    echo "$(ts) FAIL: refusing to pick one of ${#_initial_ports[@]} USB serial ports (${_initial_ports[*]}); pass --port <path> or set ALIOTH_PORT" >&2
    exit 1
  fi
  if [ "${#_initial_ports[@]}" -eq 1 ]; then
    LAST_PORT="${_initial_ports[0]}"
    echo "$(ts) using serial port ${_initial_ports[0]} (only match for $PORT_GLOB)"
  fi
fi

# Serial helper: `send PORT TEXT` or `capture PORT LOG SECONDS`.
serial() {
  python3 - "$@" <<'PY'
import fcntl, os, sys, termios, time
mode, dev = sys.argv[1], sys.argv[2]
# O_NONBLOCK open: a blocking open of /dev/tty.* waits for carrier on macOS.
fd = os.open(dev, os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
a = termios.tcgetattr(fd)
a[2] |= termios.CLOCAL
a[3] &= ~(termios.ICANON | termios.ECHO)
termios.tcsetattr(fd, termios.TCSANOW, a)
if mode == "send":
    fcntl.fcntl(fd, fcntl.F_SETFL, 0)
    os.write(fd, sys.argv[3].encode() + b"\r\n")
    sys.exit(0)
log, seconds = sys.argv[3], float(sys.argv[4])
buf, end, why = b"", time.time() + seconds, "timeout"
while time.time() < end:
    try:
        b = os.read(fd, 4096)
        if b:
            buf += b
            # Holding, or chat mode waiting for input (also takes `reboot`).
            if (b"serial commands:" in buf or b"CHAT ready" in buf
                    or b"TUI input backends:" in buf):
                why = "holding"
                break
    except BlockingIOError:
        pass
    except OSError:
        why = "port-gone"
        break
    time.sleep(0.05)
open(log, "wb").write(buf)
print(why)
PY
}

# 1. Reach fastboot, confirming alioth identity before any reboot/boot.
VERIFIED=0
for _ in $(seq 1 180); do
  if in_fastboot; then
    verify_fastboot_identity
    VERIFIED=1
    break
  fi
  if in_android; then
    verify_android_identity
    VERIFIED=1
    echo "$(ts) Android: adb reboot bootloader"
    adb -s "$SERIAL" reboot bootloader
    sleep 6
    continue
  fi
  port; p="$P"
  if [ -n "$p" ]; then
    if [ "$VERIFIED" != 1 ]; then
      echo "$(ts) FAIL: device $SERIAL is only visible on the serial port, so alioth identity cannot be confirmed; boot Android or fastboot and check identity first (recovery: hold Power 10-15 s)" >&2
      exit 1
    fi
    echo "$(ts) bare-metal kernel holding: serial reboot"
    serial send "$p" reboot || true
    sleep 8
    continue
  fi
  sleep 1
done
in_fastboot || { echo "$(ts) FAIL: phone did not reach fastboot" >&2; exit 1; }

# Confirm fastboot product again immediately before the RAM-only boot.
verify_fastboot_identity

# 2. RAM boot.
echo "$(ts) fastboot boot $IMG ($(shasum -a 256 "$IMG" | cut -c1-16))"
fastboot -s "$SERIAL" boot "$IMG" 2>&1 | tail -1
T0=$(date +%s)

# 3. Capture.
p=""
for _ in $(seq 1 "${ALIOTH_RUN_PORT_WAIT_S:-60}"); do port; p="$P"; [ -n "$p" ] && break; sleep 1; done
if [ -z "$p" ]; then
  echo "$(ts) no USB serial port within ${ALIOTH_RUN_PORT_WAIT_S:-60} s (image without bmllm.usb=acm, or early failure)"
  END="no-port"
else
  echo "$(ts) serial $p -> $LOG"
  END=$(serial capture "$p" "$LOG" "${ALIOTH_RUN_CAPTURE_S:-180}")
  echo "$(ts) console ended: $END (t+$(( $(date +%s) - T0 ))s)"
  grep -aE "PASS|FAIL|PANIC|FAILSAFE|EXCEPTION|TIMINGS|OVERFLOW" "$LOG" || true
fi

# 4. Return the phone.
if [ "$HOLD" = 1 ]; then echo "$(ts) --hold: leaving the kernel running"; exit 0; fi
# Any kernel still on the serial port (holding, chat/TUI, or a capture
# timeout) accepts `reboot`; only a vanished port means it reset itself.
if [ "$END" = "holding" ] || { [ "$END" = "timeout" ] && [ -e "$p" ]; }; then
  serial send "$p" reboot || true
fi
for _ in $(seq 1 150); do
  if in_android; then echo "$(ts) phone back in Android (t+$(( $(date +%s) - T0 ))s)"; exit 0; fi
  if in_fastboot; then echo "$(ts) phone back in fastboot (t+$(( $(date +%s) - T0 ))s)"; exit 0; fi
  sleep 1
done
echo "$(ts) FAIL: phone did not come back within 150 s; needs a Power hold" >&2
exit 1
