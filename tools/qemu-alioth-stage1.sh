#!/usr/bin/env bash
# QEMU regression test for the alioth stage-1 "paint" boot.
#
# Builds the kernel with --features alioth, boots the Image on QEMU virt
# (-M virt -cpu cortex-a76 -m 4G; RAM covers the framebuffer at 0x9c000000
# and the ramoops console at 0xb0000000), waits for the stage-1 WFE loop,
# dumps guest memory with the QEMU monitor `pmemsave` command, verifies the
# colour-bar pattern and the ramoops DBGC header, and converts the screen to
# a labelled PNG (caption "QEMU emulation of alioth stage 1 - not a device
# capture"). This is emulation only; it says nothing about physical hardware.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

update_docs=0
if [ "${1:-}" = "--update-docs" ]; then
    update_docs=1
fi

if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "qemu-alioth-stage1: qemu-system-aarch64 not found" >&2
    exit 2
fi

# The alioth feature forwards platform-alioth/embed-model, whose build script
# requires a model path even though stage 1 code does not touch the model.
export BMLLM_MODEL_PATH="${BMLLM_MODEL_PATH:-models/stories15M-q4_0.gguf}"
if [ ! -f "$BMLLM_MODEL_PATH" ]; then
    echo "qemu-alioth-stage1: model not found: $BMLLM_MODEL_PATH (run tools/models/fetch.sh)" >&2
    exit 2
fi

img=$("$root/kernel/mkimage.sh" --features alioth | tail -n 1)
if [ ! -f "$img" ]; then
    echo "qemu-alioth-stage1: kernel Image not found: $img" >&2
    exit 2
fi

mkdir -p target/alioth/qemu-stage1
work="target/alioth/qemu-stage1"
rm -f "$work/ramoops.bin" "$work/framebuffer.bin" "$work/stage1-labelled.ppm" "$work/alioth-stage1-emulated.png"

python3 - "$img" "$work" <<'PY'
import os, select, struct, subprocess, sys, time

img, work = sys.argv[1], sys.argv[2]
fb_base, fb_width, fb_height, fb_stride = 0x9C000000, 1080, 2400, 4320
ro_base, ro_size = 0xB0000000, 4 * 1024 * 1024
fb_bytes = fb_stride * fb_height

proc = subprocess.Popen(
    [
        "qemu-system-aarch64", "-M", "virt", "-cpu", "cortex-a76", "-m", "4G",
        "-display", "none", "-serial", "none", "-monitor", "stdio",
        "-kernel", img,
    ],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
)

def wait_prompt(timeout=10.0):
    deadline = time.time() + timeout
    buf = b""
    while b"(qemu) " not in buf:
        if time.time() > deadline:
            raise SystemExit("qemu-alioth-stage1: timeout waiting for QEMU monitor")
        r, _, _ = select.select([proc.stdout], [], [], 0.2)
        if r:
            chunk = os.read(proc.stdout.fileno(), 4096)
            if not chunk:
                break
            buf += chunk

def mon(cmd):
    proc.stdin.write((cmd + "\n").encode())
    proc.stdin.flush()

def pmemsave(addr, size, name):
    path = os.path.join(work, name)
    try:
        os.unlink(path)
    except FileNotFoundError:
        pass
    mon(f"pmemsave {addr:#x} {size} {path}")
    deadline = time.time() + 10.0
    while not os.path.exists(path):
        if time.time() > deadline:
            raise SystemExit(f"qemu-alioth-stage1: pmemsave timeout for {name}")
        time.sleep(0.02)
    # Wait for the whole file to be written (size is updated in place).
    last = -1
    stable = 0
    while stable < 2:
        sz = os.path.getsize(path)
        if sz == size and sz == last:
            stable += 1
        else:
            stable = 0
        last = sz
        time.sleep(0.05)
    return open(path, "rb").read()

wait_prompt()
mon("")  # sync

# Poll the ramoops console until stage 1 reaches the WFE loop (or timeout).
facts = None
deadline = time.time() + 20.0
while time.time() < deadline:
    raw = pmemsave(ro_base, 4096, "ramoops-probe.bin")
    sig, start, size = struct.unpack_from("<III", raw, 0)
    if sig == 0x43474244 and start == 0 and 12 <= size <= 4096 - 12:
        body = raw[12:12 + size].decode("utf-8", errors="replace")
        if "BMLLM alioth stage1 idle:" in body:
            facts = (sig, start, size, body)
            break
    time.sleep(0.1)

if facts is None:
    mon("quit")
    proc.wait(timeout=5)
    raise SystemExit("qemu-alioth-stage1: stage 1 did not reach the WFE loop (no ramoops record)")

sig, start, size, body = facts
assert sig == 0x43474244, f"bad ramoops sig {sig:#x}"
assert start == 0, f"unexpected ramoops start {start}"
assert size <= 2 * 1024 * 1024 - 12, "ramoops console record exceeds 2 MiB zone"
# Persist the exact record (header + log bytes) for inspection.
raw_full = pmemsave(ro_base, 12 + size, "ramoops.bin")
with open(os.path.join(work, "ramoops.txt"), "wb") as f:
    f.write(raw_full[12:12 + size])

for needle in (
    "BMLLM alioth stage1:",
    "CurrentEL=0x1 (EL1)",
    "x0=0x",
    "MIDR=0x",
    "CNTFRQ=",
    "dtb: magic=0x",
    "magic_ok=true",
    "parsed=true",
    "board_match=false",
    "model=\"linux,dummy-virt\"",
    "painted 1080x2400 stride=4320 format=Xrgb8888",
    "WFE loop",
):
    assert needle in body, f"ramoops log missing expected token: {needle!r}\n{body}"

fb = pmemsave(fb_base, fb_bytes, "framebuffer.bin")
assert len(fb) == fb_bytes, f"framebuffer dump {len(fb)} != {fb_bytes}"

def pixel(x, y):
    off = y * fb_stride + x * 4
    b, g, r, _x = fb[off:off + 4]
    return (r, g, b)

bars = [
    (0xFF0000, "RED"), (0x00FF00, "GREEN"), (0x0000FF, "BLUE"),
    (0xFFFFFF, "WHITE"), (0xFFFF00, "YELLOW"), (0x00FFFF, "CYAN"),
    (0xFF00FF, "MAGENTA"), (0xFF8000, "ORANGE"),
]
for i, (rgb, name) in enumerate(bars):
    want = ((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF)
    y = 100 + i * 112 + 10
    got = pixel(900, y)
    assert got == want, f"bar {name} at y={y}: got {got}, want {want}"

# Header and facts text must have visible non-black glyph pixels.
def non_black(x0, y0, x1, y1):
    n = 0
    for y in range(y0, y1, 2):
        for x in range(x0, x1, 2):
            if pixel(x, y) != (0, 0, 0):
                n += 1
    return n

assert non_black(24, 20, 700, 92) > 50, "stage-1 header text not visible"
assert non_black(24, 1050, 900, 1900) > 500, "stage-1 facts text not visible"
assert pixel(1070, 2390) == (0, 0, 0), "bottom-right background not black"

mon("quit")
try:
    proc.wait(timeout=5)
except subprocess.TimeoutExpired:
    proc.kill()
    raise SystemExit("qemu-alioth-stage1: QEMU did not exit")

# Convert the raw Xrgb8888 framebuffer (memory bytes B,G,R,X) to RGB rows and
# append a clearly labelled caption strip (a 5x7 bitmap font scaled 4x).
FONT = {
    " ": ["00000"] * 7,
    "-": ["00000", "00000", "00000", "11111", "00000", "00000", "00000"],
    "1": ["00100", "01100", "00100", "00100", "00100", "00100", "01110"],
    "A": ["01110", "10001", "10001", "11111", "10001", "10001", "10001"],
    "C": ["01111", "10000", "10000", "10000", "10000", "10000", "01111"],
    "D": ["11110", "10001", "10001", "10001", "10001", "10001", "11110"],
    "E": ["11111", "10000", "10000", "11110", "10000", "10000", "11111"],
    "F": ["11111", "10000", "10000", "11110", "10000", "10000", "10000"],
    "G": ["01111", "10000", "10000", "10011", "10001", "10001", "01111"],
    "H": ["10001", "10001", "10001", "11111", "10001", "10001", "10001"],
    "I": ["11111", "00100", "00100", "00100", "00100", "00100", "11111"],
    "L": ["10000", "10000", "10000", "10000", "10000", "10000", "11111"],
    "M": ["10001", "11011", "10101", "10101", "10001", "10001", "10001"],
    "N": ["10001", "11001", "10101", "10011", "10001", "10001", "10001"],
    "O": ["01110", "10001", "10001", "10001", "10001", "10001", "01110"],
    "P": ["11110", "10001", "10001", "11110", "10000", "10000", "10000"],
    "Q": ["01110", "10001", "10001", "10001", "10101", "10010", "01101"],
    "R": ["11110", "10001", "10001", "11110", "10100", "10010", "10001"],
    "S": ["01111", "10000", "10000", "01110", "00001", "00001", "11110"],
    "T": ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
    "U": ["10001", "10001", "10001", "10001", "10001", "10001", "01110"],
    "V": ["10001", "10001", "10001", "10001", "10001", "01010", "00100"],
}

caption_h = 128
cap = bytearray(caption_h * fb_width * 3)  # black
lines = [
    "QEMU EMULATION OF ALIOTH STAGE 1",
    "- NOT A DEVICE CAPTURE -",
]
scale = 4
cell_w, cell_h = 5 * scale + scale, 7 * scale + scale
for li, text in enumerate(lines):
    text_w = len(text) * cell_w - scale
    x0 = (fb_width - text_w) // 2
    y0 = 12 + li * (7 * scale + 12)
    color = (0xFF, 0x60, 0x60) if li == 0 else (0xFF, 0xFF, 0xFF)
    for ci, ch in enumerate(text):
        glyph = FONT[ch]
        for gy, row in enumerate(glyph):
            for gx, bit in enumerate(row):
                if bit == "1":
                    px0 = x0 + ci * cell_w + gx * scale
                    py0 = y0 + gy * scale
                    for dy in range(scale):
                        for dx in range(scale):
                            off = ((py0 + dy) * fb_width + (px0 + dx)) * 3
                            cap[off:off + 3] = bytes(color)

ppm = os.path.join(work, "stage1-labelled.ppm")
with open(ppm, "wb") as f:
    f.write(f"P6\n{fb_width} {fb_height + caption_h}\n255\n".encode())
    # Convert rows BGRA -> RGB.
    row = bytearray(fb_width * 3)
    for y in range(fb_height):
        base = y * fb_stride
        for x in range(fb_width):
            b = fb[base + x * 4]
            g = fb[base + x * 4 + 1]
            r = fb[base + x * 4 + 2]
            row[x * 3] = r
            row[x * 3 + 1] = g
            row[x * 3 + 2] = b
        f.write(row)
    f.write(cap)

print(f"qemu-alioth-stage1: ramoops record {size} bytes OK; colour bars + text verified")
print(f"qemu-alioth-stage1: wrote {ppm}")
PY

python3 tools/ppm2png.py "$work/stage1-labelled.ppm" --out-dir "$work"
png="$work/stage1-labelled.png"
if [ ! -f "$png" ]; then
    echo "qemu-alioth-stage1: PNG conversion failed" >&2
    exit 1
fi
out_png="$work/alioth-stage1-emulated.png"
cp "$png" "$out_png"
if [ "$update_docs" -eq 1 ]; then
    mkdir -p docs/screenshots
    cp "$out_png" docs/screenshots/alioth-stage1-emulated.png
    out_png="docs/screenshots/alioth-stage1-emulated.png"
fi
echo "qemu-alioth-stage1: PASS (QEMU emulation of alioth stage 1 - not a device capture; png=$out_png)"
