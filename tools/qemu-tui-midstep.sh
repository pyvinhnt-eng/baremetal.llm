#!/usr/bin/env bash
# Input inside engine steps, on QEMU: taps during a reply get their mark from
# inside the step, a tap on Stop ends the reply, and the latency line parses.
# Runs once with bmllm.midstep=on and once with off.
#
# EMULATED (QEMU virt TCG; not physical hardware): the times say nothing about
# the phone.
# usage: tools/qemu-tui-midstep.sh
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "SKIP: qemu-system-aarch64 not found"
    exit 0
fi
model="${BMLLM_MODEL_PATH:-models/smollm2-135m-instruct-q4_0.gguf}"
if [ ! -f "$model" ]; then
    echo "SKIP: missing model $model"
    exit 0
fi
export BMLLM_MODEL_PATH="$model"

img=$(kernel/mkimage.sh --features embed-model | tail -n 1)
work="$root/target/qemu-tui-midstep"
rm -rf "$work"
mkdir -p "$work"
cp "$img" "$work/kernel.img"

python3 - "$work" <<'PY'
import json, os, socket, subprocess, sys, tempfile, time

work = sys.argv[1]
W, H = 768, 1024


class Boot:
    def __init__(self, name, extra):
        self.log = os.path.join(work, f"serial-{name}.log")
        qmp = os.path.join(tempfile.mkdtemp(prefix="bmllm-mid-"), "qmp")
        self.qemu = subprocess.Popen(
            ["qemu-system-aarch64", "-M", "virt,gic-version=3", "-cpu", "cortex-a76",
             "-smp", "4", "-m", "2G", "-display", "none", "-device", "ramfb",
             "-global", "virtio-mmio.force-legacy=false",
             "-device", "virtio-keyboard-device", "-device", "virtio-tablet-device",
             "-kernel", os.path.join(work, "kernel.img"),
             "-append", f"bmllm.mode=tui bmllm.thermal=allow-nosensor bmllm.fb={W}x{H} {extra}",
             "-serial", f"file:{self.log}", "-qmp", f"unix:{qmp},server=on,wait=off",
             "-monitor", "none"],
            stdin=subprocess.DEVNULL)
        deadline = time.time() + 30
        while not os.path.exists(qmp):
            assert time.time() < deadline, "no QMP socket"
            time.sleep(0.05)
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.connect(qmp)
        self.replies = self.sock.makefile("r")
        self.replies.readline()
        self.cmd("qmp_capabilities")

    def cmd(self, execute, arguments=None):
        msg = {"execute": execute, **({"arguments": arguments} if arguments else {})}
        self.sock.sendall(json.dumps(msg).encode() + b"\n")
        while True:
            reply = json.loads(self.replies.readline())
            assert "error" not in reply, reply
            if "return" in reply:
                return reply["return"]

    def lines(self):
        with open(self.log, errors="replace") as f:
            return [l.rstrip() for l in f]

    def wait(self, text, timeout=120, after=0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            found = [l for l in self.lines()[after:] if text in l]
            if found:
                return found[-1]
            assert self.qemu.poll() is None, "QEMU exited"
            time.sleep(0.05)
        raise AssertionError(f"no line with {text!r}; see {self.log}")

    def hit(self, name):
        x, y, w, h = map(int, self.wait(f"TUI HIT {name} ").split()[-4:])
        return x + w // 2, y + h // 2

    def events(self, events):
        self.cmd("input-send-event", {"events": events})

    def tap(self, x, y):
        self.events([
            {"type": "abs", "data": {"axis": "x", "value": x * 32768 // W}},
            {"type": "abs", "data": {"axis": "y", "value": y * 32768 // H}},
            {"type": "btn", "data": {"down": True, "button": "touch"}}])
        time.sleep(0.05)
        self.events([{"type": "btn", "data": {"down": False, "button": "touch"}}])

    def key(self, qcode):
        for down in (True, False):
            self.events([{"type": "key", "data": {
                "down": down, "key": {"type": "qcode", "data": qcode}}}])
        time.sleep(0.03)

    def type(self, text):
        for ch in text:
            self.key({" ": "spc"}.get(ch, ch))

    def close(self):
        self.qemu.kill()
        self.qemu.wait()


def latency(line):
    return json.loads(line[line.index("{"):])


for mode in ("on", "off"):
    boot = Boot(mode, f"bmllm.midstep={mode}")
    try:
        boot.wait("TUI HOME RENDERED")
        boot.wait(f"TUI midstep={mode}")
        boot.tap(*boot.hit("nav_chat"))
        boot.wait("TUI screen=chat")
        boot.type("tell me a long story")
        mark = len(boot.lines())
        boot.key("ret")
        boot.wait("TUI CHAT state=generating", after=mark)
        boot.wait("TUI tokens=3 ", after=mark)
        # Taps on the conversation: nothing to do but show they were seen.
        for i in range(8):
            boot.tap(200 + 40 * i, 300)
            time.sleep(0.35)
        stop = boot.hit("chat_stop")
        before = len(boot.lines())
        boot.tap(*stop)
        boot.wait("TUI CHAT state=idle", after=before)
        line = latency(boot.wait("TUI LATENCY reason=generation_end", after=before))
        print(f"midstep={mode} {json.dumps(line)}")
        assert line["midstep"] == (mode == "on")
        assert line["read_gap_us"]["n"] > 0
        if mode == "on":
            assert line["polls"] > 0, "no turn inside a step"
            assert line["read_to_draw_us"]["n"] >= 8, "taps without feedback"
        else:
            assert line["polls"] == 0
        # The next prompt works.
        boot.type("hi")
        mark = len(boot.lines())
        boot.key("ret")
        boot.wait("TUI CHAT state=generating", after=mark)
        boot.wait("TUI CHAT state=", after=mark + 1)
        print(f"midstep={mode} PASS")
    finally:
        boot.close()
print("qemu-tui-midstep: PASS")
PY
