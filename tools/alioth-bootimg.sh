#!/usr/bin/env bash
# Build target/alioth/bmllm-alioth-boot.img (Android boot header v1, page 2048,
# base 0x10000000, kernel_offset 0x8000). The kernel payload is
# gzip(Image) with the user-supplied alioth DTB appended; by default the Image
# is built from kernel/ with `--features alioth` (stage-1 paint boot, stage 2
# opt-in/off). BUILD ONLY: this script never touches a device or fastboot.
#
# Usage:
#   tools/alioth-bootimg.sh --dtb alioth.dtb [--image <kernel Image>] [--out <path>]
#       [--cmdline <bmllm.* tokens>] [--no-failsafe]
#
# An image that enters stage 2 must carry all three failsafe bootargs
# (bmllm.failsafe=reset, bmllm.wdt=on, bmllm.deadline=<seconds>), so a crash or
# hang returns the phone to Android. --no-failsafe builds one without them.
#
# The DTB must come from the user's own phone:
#   adb exec-out su -c 'cat /sys/firmware/fdt' > alioth.dtb
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

# H-H5: strictly host-side; refuse any device/storage-related argument and
# never execute fastboot, flash/erase, dd, or slot writes. Print the manual
# RAM-only command for the user instead.
for arg in "$@"; do
    case "$arg" in
        *fastboot*|*flash*|*erase*|*set-active*|*dd*)
            echo "alioth-bootimg: refusing device/storage-related argument: $arg" >&2
            echo "This builder only writes target/alioth/*.img on the host." >&2
            echo "After review, run the RAM-only boot manually:" >&2
            echo "  fastboot boot target/alioth/bmllm-alioth-boot.img" >&2
            exit 2
            ;;
    esac
done

MKBOOTIMG_COMMIT="34bc8bfb493401f7aadbd3b434f9fbfa521e9301"
MKBOOTIMG_SHA256="2a8d05d34110f66c463668f43fc812ce2e46e66459c347eaadb080271df69aa8"
MKBOOTIMG_URL="https://android.googlesource.com/platform/system/tools/mkbootimg/+/${MKBOOTIMG_COMMIT}/mkbootimg.py?format=TEXT"
CACHE_DIR="target/alioth/cache"
MKBOOTIMG="$CACHE_DIR/mkbootimg.py"
WORK_DIR="target/alioth/work"

dtb=""
image=""
out="target/alioth/bmllm-alioth-boot.img"
cmdline=""
no_failsafe=0

usage() {
    echo "usage: tools/alioth-bootimg.sh --dtb <alioth.dtb> [--image <Image>] [--out <path>]"
    echo "  --dtb    required: DTB extracted from the user's own alioth:"
    echo "           adb exec-out su -c 'cat /sys/firmware/fdt' > alioth.dtb"
    echo "  --image  optional: raw arm64 Image (default: build kernel with kernel/mkimage.sh --features alioth)"
    echo "  --out    optional: output boot image (default: target/alioth/bmllm-alioth-boot.img)"
    echo "  --cmdline optional: boot image cmdline, bmllm.* tokens only, e.g."
    echo "           'bmllm.stage=2 bmllm.mode=infer bmllm.failsafe=reset bmllm.wdt=on"
    echo "           bmllm.deadline=300' (ABL appends its own args)"
    echo "  --no-failsafe optional: allow a stage-2 image without all of"
    echo "           bmllm.failsafe=reset bmllm.wdt=on bmllm.deadline=<seconds>;"
    echo "           a crash or hang then needs a 10-15 s Power-button hold"
    echo "This tool never executes fastboot or writes a device; deploy with:"
    echo "  fastboot boot target/alioth/bmllm-alioth-boot.img"
}

while [ $# -gt 0 ]; do
    case "$1" in
        --dtb)
            [ $# -ge 2 ] || { usage >&2; exit 2; }
            dtb="$2"
            shift 2
            ;;
        --image)
            [ $# -ge 2 ] || { usage >&2; exit 2; }
            image="$2"
            shift 2
            ;;
        --out)
            [ $# -ge 2 ] || { usage >&2; exit 2; }
            out="$2"
            shift 2
            ;;
        --cmdline)
            [ $# -ge 2 ] || { usage >&2; exit 2; }
            cmdline="$2"
            shift 2
            ;;
        --no-failsafe)
            no_failsafe=1
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "alioth-bootimg: unknown argument: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

for tok in $cmdline; do
    case "$tok" in
        bmllm.*=*) ;;
        *)
            echo "alioth-bootimg: --cmdline accepts only bmllm.* tokens, got: $tok" >&2
            exit 2
            ;;
    esac
done
export BMLLM_BOOT_CMDLINE="$cmdline"

# Same reading as platform/alioth/src/failsafe.rs: exact tokens, and the first
# deadline token must be a positive number of seconds.
stage2=0; has_reset=0; has_wdt=0; deadline=""
for tok in $cmdline; do
    case "$tok" in
        bmllm.stage=2) stage2=1 ;;
        bmllm.failsafe=reset) has_reset=1 ;;
        bmllm.wdt=on) has_wdt=1 ;;
        bmllm.deadline=*) [ -n "$deadline" ] || deadline="${tok#bmllm.deadline=}" ;;
    esac
done
missing=""
[ "$has_reset" -eq 1 ] || missing="$missing bmllm.failsafe=reset"
[ "$has_wdt" -eq 1 ] || missing="$missing bmllm.wdt=on"
[[ "$deadline" =~ ^0*[1-9][0-9]{0,5}$ ]] || missing="$missing bmllm.deadline=<seconds>"
missing="${missing# }"
if [ "$no_failsafe" -eq 1 ]; then
    if [ -n "$missing" ]; then
        echo "alioth-bootimg: WARNING: --no-failsafe: building without $missing" >&2
    fi
    missing=""
elif [ "$stage2" -eq 1 ] && [ -n "$missing" ]; then
    echo "alioth-bootimg: refusing a stage-2 image without failsafes; missing: $missing" >&2
    echo "Add them to --cmdline, or pass --no-failsafe to accept a phone that may hang." >&2
    exit 2
fi
# A kernel built with stage 2 always on is caught once its manifest is read.
export BMLLM_FAILSAFE_MISSING="$missing"

if [ -z "$dtb" ]; then
    echo "alioth-bootimg: --dtb is required; do not invent an alioth DTB." >&2
    echo "Extract it from your own device: adb exec-out su -c 'cat /sys/firmware/fdt' > alioth.dtb" >&2
    usage >&2
    exit 2
fi
if [ ! -f "$dtb" ]; then
    echo "alioth-bootimg: DTB not found: $dtb" >&2
    exit 2
fi
if [ "$(head -c 4 "$dtb" | od -An -tx1 | tr -d ' \n')" != "d00dfeed" ]; then
    echo "alioth-bootimg: $dtb does not start with FDT magic d00dfeed" >&2
    exit 2
fi

# ABL selects the DTB by qcom,msm-id = <356 0x20001> and qcom,board-id = <44 0>.
if command -v fdtget >/dev/null 2>&1; then
    msm=$(fdtget -t u "$dtb" / qcom,msm-id 2>/dev/null || true)
    board=$(fdtget -t u "$dtb" / qcom,board-id 2>/dev/null || true)
    if [ -z "$msm" ] || [ -z "$board" ]; then
        echo "alioth-bootimg: DTB is missing qcom,msm-id or qcom,board-id (ABL will not match)" >&2
        exit 1
    fi
    # shellcheck disable=SC2086
    set -- $msm
    msm0="${1:-}"; msm1="${2:-}"
    # shellcheck disable=SC2086
    set -- $board
    board0="${1:-}"; board1="${2:-}"
    if [ "$msm0" != "356" ] || [ "$msm1" != "131073" ] || [ "$board0" != "44" ] || [ "$board1" != "0" ]; then
        echo "alioth-bootimg: DTB IDs mismatch: qcom,msm-id=<$msm0 $msm1> (want 356 131073/0x20001), qcom,board-id=<$board0 $board1> (want 44 0)" >&2
        exit 1
    fi
    echo "alioth-bootimg: DTB IDs OK: qcom,msm-id=<$msm0 $msm1> qcom,board-id=<$board0 $board1>"
else
    echo "alioth-bootimg: fdtget not available; skipped qcom,msm-id / qcom,board-id verification" >&2
fi

if [ -z "$image" ]; then
    # Build the alioth kernel variant (stage-1 paint boot by default; stage 2
    # is opt-in via bootarg/compile-time feature, never enabled here). The
    # alioth feature forwards platform-alioth/embed-model, so the build script
    # needs a model path even for the stage-1-only image.
    export BMLLM_MODEL_PATH="${BMLLM_MODEL_PATH:-models/stories15M-q4_0.gguf}"
    if [ ! -f "$BMLLM_MODEL_PATH" ]; then
        echo "alioth-bootimg: model not found: $BMLLM_MODEL_PATH (set BMLLM_MODEL_PATH or run tools/models/fetch.sh)" >&2
        exit 2
    fi
    image=$("$root/kernel/mkimage.sh" --features alioth | tail -n 1)
fi
if [ ! -f "$image" ]; then
    echo "alioth-bootimg: kernel Image not found: $image" >&2
    exit 2
fi

python3 - "$image" "$dtb" "$MKBOOTIMG" "$MKBOOTIMG_SHA256" "$MKBOOTIMG_COMMIT" "$out" <<'PY'
import base64, datetime, hashlib, json, os, subprocess, sys, urllib.request

image, dtb_path, mkbootimg, want_sha, commit, out = sys.argv[1:7]

# Validate the arm64 Linux Image header magic "ARM\x64" at offset 0x38.
img = open(image, "rb").read()
if len(img) < 64 or img[0x38:0x3C] != b"ARM\x64":
    raise SystemExit(f"alioth-bootimg: {image} lacks the ARM64 Image header magic")

# The kernel manifest written under the mkimage lock must agree with the
# exact file about to be packed, and must say this is the alioth variant. A
# QEMU Image packed here hangs the phone with no watchdog (Phase 22 P22-07).
kernel_manifest_path = image + ".manifest.json"
if not os.path.isfile(kernel_manifest_path):
    raise SystemExit(
        f"alioth-bootimg: kernel manifest missing: {kernel_manifest_path}; "
        "build the Image with kernel/mkimage.sh --features alioth"
    )
try:
    with open(kernel_manifest_path, "r", encoding="utf-8") as fh:
        kernel_manifest = json.load(fh)
except (OSError, json.JSONDecodeError) as exc:
    raise SystemExit(f"alioth-bootimg: cannot read kernel manifest {kernel_manifest_path}: {exc}")
if kernel_manifest.get("platform") != "alioth":
    raise SystemExit(
        f"alioth-bootimg: {image} manifest platform is {kernel_manifest.get('platform')!r}, "
        "not 'alioth'; refusing to package a non-alioth kernel"
    )
features = kernel_manifest.get("cargo_features", [])
if isinstance(features, str):
    features = features.replace(",", " ").split()
always_stage2 = sorted(set(features) & {"alioth-stage2", "alioth-smp"})
missing = os.environ.get("BMLLM_FAILSAFE_MISSING", "")
if always_stage2 and missing:
    raise SystemExit(
        f"alioth-bootimg: refusing a stage-2 image without failsafes: the kernel was built with "
        f"{', '.join(always_stage2)}, which always enters stage 2; missing: {missing} "
        "(add them to --cmdline, or pass --no-failsafe)"
    )
img_sha = hashlib.sha256(img).hexdigest()
if kernel_manifest.get("image_sha256") != img_sha:
    raise SystemExit(
        f"alioth-bootimg: kernel manifest sha256 mismatch for {image}: "
        f"manifest has {kernel_manifest.get('image_sha256')}, file is {img_sha}; refusing "
        "(concurrent rebuild or wrong manifest?)"
    )

# Embedded variant marker: cheap string in the raw Image that says which board
# the kernel was built for. Reject QEMU images even if a manifest was forged or
# stale, and reject unknown/old images without the alioth marker.
if b"BMLLM_VARIANT:qemu-virt" in img:
    raise SystemExit(f"alioth-bootimg: {image} carries the QEMU variant marker; refusing")
if b"BMLLM_VARIANT:alioth" not in img:
    raise SystemExit(f"alioth-bootimg: {image} lacks the embedded alioth variant marker; refusing")

# A kernel built without the alioth feature hangs the phone with no watchdog.
if b"BMLLM: cpufreq summary" not in img:
    raise SystemExit(f"alioth-bootimg: {image} is not an alioth kernel (no alioth platform code); refusing")

if not os.path.exists(mkbootimg) or hashlib.sha256(open(mkbootimg, "rb").read()).hexdigest() != want_sha:
    os.makedirs(os.path.dirname(mkbootimg), exist_ok=True)
    if not mkbootimg.endswith(".py"):
        pass
    print(f"alioth-bootimg: fetching AOSP mkbootimg.py @ {commit}")
    url = (f"https://android.googlesource.com/platform/system/tools/mkbootimg/"
           f"+/{commit}/mkbootimg.py?format=TEXT")
    with urllib.request.urlopen(url, timeout=60) as r:
        raw = base64.b64decode(r.read())
    got = hashlib.sha256(raw).hexdigest()
    if got != want_sha:
        raise SystemExit(f"alioth-bootimg: mkbootimg.py sha256 mismatch: got {got}, want {want_sha}")
    tmp = mkbootimg + ".tmp"
    open(tmp, "wb").write(raw)
    os.replace(tmp, mkbootimg)

work = "target/alioth/work"
os.makedirs(work, exist_ok=True)
os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
gz_path = os.path.join(work, "Image.gz")
payload = os.path.join(work, "kernel_payload")
# gzip -n (no timestamp/name) + appended DTB.
subprocess.run(["gzip", "-n", "-9", "-c", image], stdout=open(gz_path, "wb"), check=True)
dtb = open(dtb_path, "rb").read()
with open(payload, "wb") as f:
    f.write(open(gz_path, "rb").read())
    f.write(dtb)

subprocess.run([
    sys.executable, mkbootimg,
    "--kernel", payload,
    "--base", "0x10000000",
    "--kernel_offset", "0x8000",
    "--ramdisk_offset", "0x16000000",
    "--tags_offset", "0x100",
    "--pagesize", "2048",
    "--header_version", "1",
    "--board", "alioth",
    "--cmdline", os.environ.get("BMLLM_BOOT_CMDLINE", ""),
    "--output", out,
], check=True)

data = open(out, "rb").read()
if data[:8] != b"ANDROID!":
    raise SystemExit("alioth-bootimg: output lacks ANDROID! magic")
import struct
kernel_size = struct.unpack_from("<I", data, 8)[0]
kernel_addr = struct.unpack_from("<I", data, 12)[0]
page_size = struct.unpack_from("<I", data, 36)[0]
header_version = struct.unpack_from("<I", data, 40)[0]
if kernel_addr != 0x10008000 or page_size != 2048 or header_version != 1:
    raise SystemExit(f"alioth-bootimg: bad header geometry addr={kernel_addr:#x} page={page_size} ver={header_version}")
if kernel_size != len(open(payload, "rb").read()):
    raise SystemExit("alioth-bootimg: kernel_size does not match payload")

# Write the boot-image manifest next to the image. `tools/alioth-run.sh`
# verifies this sha256/platform pair before any `fastboot boot`.
root = os.getcwd()
git_commit = "unknown"
try:
    git_commit = subprocess.check_output(
        ["git", "-C", root, "rev-parse", "HEAD"], text=True, stderr=subprocess.DEVNULL
    ).strip()
except Exception:
    pass
git_dirty = False
try:
    status = subprocess.check_output(
        ["git", "-C", root, "status", "--porcelain", "--untracked-files=no"],
        text=True, stderr=subprocess.DEVNULL,
    )
    git_dirty = bool(status.strip())
except Exception:
    pass
dtb_sha = hashlib.sha256(dtb).hexdigest()
data_sha = hashlib.sha256(data).hexdigest()
manifest = {
    "schema": "bmllm-alioth-boot-image-manifest-v1",
    "platform": "alioth",
    "git_commit": git_commit,
    "git_dirty": git_dirty,
    "cargo_features": kernel_manifest.get("cargo_features", []),
    "cmdline": os.environ.get("BMLLM_BOOT_CMDLINE", ""),
    "dtb_sha256": dtb_sha,
    "image_sha256": data_sha,
    "image_size_bytes": len(data),
    "build_time_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "kernel_image_sha256": img_sha,
    "kernel_manifest_sha256": hashlib.sha256(open(kernel_manifest_path, "rb").read()).hexdigest(),
}
manifest_path = out + ".manifest.json"
tmp_manifest = manifest_path + ".tmp"
with open(tmp_manifest, "w", encoding="utf-8") as fh:
    json.dump(manifest, fh, indent=2, sort_keys=True)
    fh.write("\n")
os.replace(tmp_manifest, manifest_path)
print(f"alioth-bootimg: wrote {out} ({len(data)} bytes): header v1 page=2048 base=0x10000000 kernel_addr=0x10008000 kernel_size={kernel_size} payload=gzip(Image)+dtb({len(dtb)} B)")
print(f"alioth-bootimg: manifest {manifest_path} platform=alioth dtb_sha256={dtb_sha[:16]}...")
print(f"alioth-bootimg: sha256 {data_sha}  {out}")
PY

echo "alioth-bootimg: host-only build complete; no fastboot command was executed."
echo "alioth-bootimg: after review, run the RAM-only boot manually: fastboot boot $out"
