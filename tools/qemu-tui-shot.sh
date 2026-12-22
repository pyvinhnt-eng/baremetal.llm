#!/usr/bin/env bash
# Headless QEMU TUI screenshot script: boots the embedded-model kernel in
# `bmllm.mode=tui` with ramfb + virtio-keyboard/tablet, drives the UI through
# QMP `input-send-event` absolute tablet taps on the on-screen virtual
# keyboard, and uses QMP screendump to save target/qemu-shots/home.ppm and
# target/qemu-shots/chat.ppm.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "qemu-tui-shot: qemu-system-aarch64 not found" >&2
    exit 2
fi

model="${BMLLM_MODEL_PATH:-models/stories15M-q4_0.gguf}"
if [ ! -f "$model" ]; then
    tools/models/fetch.sh
fi
export BMLLM_MODEL_PATH="$model"

img=$("$root/kernel/mkimage.sh" --features embed-model | tail -n 1)
shots="$root/target/qemu-shots"
mkdir -p "$shots"
rm -f "$shots/home.ppm" "$shots/chat.ppm" "$shots/tui-serial.log"

python3 - "$img" "$shots" <<'PY'
import json, os, re, select, socket, subprocess, sys, tempfile, time

img, shots = sys.argv[1], sys.argv[2]
tmp = tempfile.mkdtemp(prefix="bmllm-tui-")
ser_path = os.path.join(tmp, "serial.sock")
qmp_path = os.path.join(tmp, "qmp.sock")
log_path = os.path.join(shots, "tui-serial.log")

qemu_cmd = [
    "qemu-system-aarch64",
    "-M", "virt,gic-version=3",
    "-cpu", "cortex-a76",
    "-smp", "4",
    "-m", "2G",
    "-display", "none",
    "-device", "ramfb",
    # Agent C's virtio-input driver negotiates the modern (v2) transport.
    "-global", "virtio-mmio.force-legacy=false",
    "-device", "virtio-keyboard-device",
    "-device", "virtio-tablet-device",
    "-kernel", img,
    "-append", "bmllm.mode=tui bmllm.thermal=allow-nosensor",
    "-serial", f"unix:{ser_path},server=on,wait=off",
    "-qmp", f"unix:{qmp_path},server=on,wait=off",
    "-monitor", "none",
]
qemu = subprocess.Popen(
    qemu_cmd,
    stdin=subprocess.DEVNULL,
    stdout=subprocess.PIPE,
    stderr=subprocess.STDOUT,
)

def connect(path, timeout=30.0):
    deadline = time.time() + timeout
    while time.time() < deadline:
        if os.path.exists(path):
            try:
                s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                s.connect(path)
                return s
            except OSError:
                pass
        if qemu.poll() is not None:
            raise RuntimeError(f"qemu exited early (rc={qemu.returncode})")
        time.sleep(0.05)
    raise RuntimeError(f"timed out waiting for socket {path}")

qmp_buf = bytearray()

def qmp_read_message(timeout=5.0):
    qmp_sock.settimeout(timeout)
    while b"\n" not in qmp_buf:
        chunk = qmp_sock.recv(4096)
        if not chunk:
            raise RuntimeError("QMP socket closed")
        qmp_buf.extend(chunk)
    idx = qmp_buf.index(b"\n")
    line = bytes(qmp_buf[:idx])
    del qmp_buf[:idx + 1]
    return json.loads(line.decode("utf-8"))

def qmp_cmd(execute, arguments=None):
    msg = {"execute": execute}
    if arguments is not None:
        msg["arguments"] = arguments
    qmp_sock.sendall(json.dumps(msg).encode("utf-8") + b"\n")
    while True:
        reply = qmp_read_message()
        if "return" in reply:
            return reply["return"]
        if "error" in reply:
            raise RuntimeError(f"QMP {execute} error: {reply['error']}")
        # Ignore asynchronous QMP events.

serial_log = bytearray()

def drain_serial(wait=0.05):
    end = time.time() + wait
    while True:
        remaining = end - time.time()
        if remaining <= 0:
            break
        r, _, _ = select.select([ser_sock], [], [], min(remaining, 0.05))
        if not r:
            continue
        try:
            data = ser_sock.recv(4096)
        except OSError:
            break
        if not data:
            break
        serial_log.extend(data)
        with open(log_path, "wb") as f:
            f.write(serial_log)

def wait_for(needle, timeout):
    deadline = time.time() + timeout
    while time.time() < deadline:
        drain_serial(0.1)
        if needle.encode() in serial_log:
            return True
        if qemu.poll() is not None:
            raise RuntimeError(f"qemu exited early (rc={qemu.returncode})")
    return False

def tablet_tap(px, py, hold=0.07):
    """Abs tablet tap in framebuffer pixels via QMP input-send-event.

    Down and Up are sent as separate QMP commands so each produces its own
    EV_SYN report (the decoder flushes one touch event per SYN), with a hold
    and debounce gap long enough for the polled guest loop.
    """
    raw_x = max(0, min(32767, int(px * 32768 / 1024)))
    raw_y = max(0, min(32767, int(py * 32768 / 768)))
    qmp_cmd("input-send-event", {
        "events": [
            {"type": "abs", "data": {"axis": "x", "value": raw_x}},
            {"type": "abs", "data": {"axis": "y", "value": raw_y}},
            {"type": "btn", "data": {"down": True, "button": "touch"}},
        ]
    })
    time.sleep(hold)
    qmp_cmd("input-send-event", {
        "events": [
            {"type": "btn", "data": {"down": False, "button": "touch"}},
        ]
    })
    time.sleep(0.07)

def screendump(name):
    path = os.path.join(shots, name)
    if os.path.exists(path):
        os.remove(path)
    # Pause the vCPU so QMP reads a coherent frame (ramfb maps guest RAM and
    # the guest may be mid-render in the main loop).
    qmp_cmd("stop")
    time.sleep(0.1)
    qmp_cmd("screendump", {"filename": path})
    qmp_cmd("cont")
    deadline = time.time() + 5.0
    while time.time() < deadline:
        if os.path.exists(path) and os.path.getsize(path) > 0:
            break
        time.sleep(0.05)
    if not os.path.exists(path) or os.path.getsize(path) == 0:
        raise RuntimeError(f"screendump did not create {path}")
    with open(path, "rb") as f:
        magic = f.readline().strip()
        dims = f.readline().strip()
    if magic != b"P6":
        raise RuntimeError(f"unexpected screendump format in {path}: {magic!r}")
    print(f"qemu-tui-shot: wrote {path} ({os.path.getsize(path)} bytes, P6 {dims.decode()})")

def parse_keycaps():
    text = serial_log.decode("utf-8", "replace")
    caps = {}
    for m in re.finditer(r"^BMLLM: TUI KEYCAP (\S+) (\d+) (\d+) (\d+) (\d+)\s*$", text, re.M):
        label = m.group(1)
        x, y, w, h = (int(m.group(i)) for i in range(2, 6))
        caps[label] = (x + w // 2, y + h // 2)
    return caps

saved_home = False
saved_chat = False
try:
    qmp_sock = connect(qmp_path)
    qmp_read_message()  # greeting
    qmp_cmd("qmp_capabilities")
    ser_sock = connect(ser_path)

    if not wait_for("BMLLM: TUI HOME RENDERED", 120.0):
        raise RuntimeError("timed out waiting for Home screen render")
    drain_serial(0.3)
    screendump("home.ppm")
    saved_home = True

    # Persistent bottom navigation at 1024x768: status 32 px top, nav is the
    # bottom 76 px (min touch target = 768/10), tab Chat is the first quarter
    # (center x=128, y=730).
    tablet_tap(128, 730)
    if not wait_for("BMLLM: TUI screen=chat", 15.0):
        raise RuntimeError("timed out waiting for Chat screen after tapping menu")
    if not wait_for("BMLLM: TUI KEYCAP ENTER", 10.0):
        raise RuntimeError("timed out waiting for virtual keyboard keycaps")
    drain_serial(0.2)
    keycaps = parse_keycaps()
    for needed in ["SHIFT", "o", "n", "c", "e", "SPACE", "u", "p", "a", "t", "i", "m", "ENTER"]:
        if needed not in keycaps:
            raise RuntimeError(f"missing virtual keyboard keycap: {needed}")

    # Tap the on-screen keyboard: Shift + "once upon a time" + ENTER.
    def key(label):
        x, y = keycaps[label]
        tablet_tap(x, y)

    key("SHIFT")
    key("o")
    for ch in "nce":
        key(ch)
    key("SPACE")
    for ch in "upon":
        key(ch)
    key("SPACE")
    key("a")
    key("SPACE")
    for ch in "time":
        key(ch)
    key("ENTER")

    if not wait_for("BMLLM: TUI tokens=8 ", 180.0):
        raise RuntimeError("timed out waiting for 8 generated tokens on Chat screen")
    # Tap the composer Stop button (Chat left column composer row; x=303..379,
    # y=236..312 at 1024x768) to freeze the screen with the few generated
    # tokens visible, then take a coherent screenshot.
    tablet_tap(341, 274)
    time.sleep(0.5)
    drain_serial(0.2)
    screendump("chat.ppm")
    saved_chat = True

    qmp_cmd("quit")
except Exception as exc:
    print(f"qemu-tui-shot: FAIL: {exc}", file=sys.stderr)
    try:
        with open(log_path, "wb") as f:
            f.write(serial_log)
        print(serial_log.decode("utf-8", "replace")[-3000:], file=sys.stderr)
    except Exception:
        pass
    sys.exit(1)
finally:
    try:
        ser_sock.close()
    except Exception:
        pass
    try:
        qmp_sock.close()
    except Exception:
        pass
    try:
        qemu.wait(timeout=5)
    except Exception:
        qemu.terminate()
        try:
            qemu.wait(timeout=5)
        except Exception:
            qemu.kill()

if not (saved_home and saved_chat):
    sys.exit(1)
print("qemu-tui-shot: PASS")
PY
