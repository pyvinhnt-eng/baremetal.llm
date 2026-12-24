#!/usr/bin/env bash
# Scripted real QEMU TUI scenarios (Emulated QEMU evidence, not synthetic).
# Boots the embedded-model kernel in bmllm.mode=tui with ramfb + virtio
# keyboard/tablet and drives the UI with QMP tablet/keyboard events,
# capturing PPM screendumps converted to PNG under
# docs/screenshots/phase14/qemu/ and structured responsiveness data under
# benchmarks/results/phase14-ui/.
#
# Usage:
#   BMLLM_MODEL_PATH=models/stories15M-q4_0.gguf tools/qemu-tui-scenario.sh
#   QEMU_SCENARIO_RESOLUTIONS="1024x768 768x1024" tools/qemu-tui-scenario.sh
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "qemu-tui-scenario: qemu-system-aarch64 not found" >&2
    exit 2
fi

model="${BMLLM_MODEL_PATH:-models/stories15M-q4_0.gguf}"
if [ ! -f "$model" ]; then
    tools/models/fetch.sh
fi
export BMLLM_MODEL_PATH="$model"
model_abs=$(cd "$(dirname "$model")" && pwd)/$(basename "$model")

img=$("$root/kernel/mkimage.sh" --features embed-model | tail -n 1)
case "$img" in
    /*) img_abs="$img" ;;
    *) img_abs="$root/$img" ;;
esac

resolutions="${QEMU_SCENARIO_RESOLUTIONS:-1024x768 768x1024}"
png_dir="$root/docs/screenshots/phase14/qemu"
raw_dir="$root/benchmarks/results/phase14-ui"
mkdir -p "$png_dir" "$raw_dir"

git_commit=$(git -C "$root" rev-parse HEAD 2>/dev/null || echo unknown)
kernel_version=$(awk '/^version = / {gsub(/"/, "", $3); print $3; exit}' "$root/kernel/Cargo.toml")
build_id="${kernel_version:-0.1.0}+g${git_commit:0:12}-release"

for res in $resolutions; do
    width=${res%x*}
    height=${res#*x}
    shots="$root/target/qemu-scenario/$res"
    mkdir -p "$shots"
    rm -f "$shots"/*.ppm "$shots"/*.log
    python3 - "$img_abs" "$shots" "$width" "$height" "$png_dir" \
        "$raw_dir/qemu-tui-$res.json" "$res" "$model_abs" "$root" \
        "$git_commit" "$build_id" <<'PY'
import datetime
import json
import os
import re
import select
import socket
import subprocess
import sys
import tempfile
import time

img, shots, width_s, height_s, png_dir, raw_json, res, model_path, root, git_commit, build_id = sys.argv[1:12]
W = int(width_s)
H = int(height_s)
tmp = tempfile.mkdtemp(prefix=f"bmllm-tui-scenario-{res}-")
ser_raw_path = os.path.join(shots, f"serial-raw-{res}.log")
qmp_path = os.path.join(tmp, "qmp.sock")
serial_log_path = os.path.join(os.path.dirname(raw_json), f"qemu-tui-{res}-serial.log")

qemu_cmd = [
    "qemu-system-aarch64",
    "-M", "virt,gic-version=3",
    "-cpu", "cortex-a76",
    "-smp", "4",
    "-m", "2G",
    "-display", "none",
    "-device", "ramfb",
    "-global", "virtio-mmio.force-legacy=false",
    "-device", "virtio-keyboard-device",
    "-device", "virtio-tablet-device",
    "-kernel", img,
    "-append", f"bmllm.mode=tui bmllm.thermal=allow-nosensor bmllm.fb={W}x{H}",
    "-serial", f"file:{ser_raw_path}",
    "-qmp", f"unix:{qmp_path},server=on,wait=off",
    "-monitor", "none",
]


def sanitize_record_path(value):
    """Remove worktree-local and temporary absolute paths from raw records."""
    value = value.replace(root + "/", "")
    if value == root:
        value = "."
    value = value.replace(tmp, "<tmp>")
    return value


qemu_record_cmd = [sanitize_record_path(arg) for arg in qemu_cmd]
command_record = "BMLLM_MODEL_PATH=models/%s tools/qemu-tui-scenario.sh" % os.path.basename(model_path)
qemu = subprocess.Popen(
    qemu_cmd,
    stdin=subprocess.DEVNULL,
    stdout=subprocess.PIPE,
    stderr=subprocess.STDOUT,
)


def connect(path, timeout=60.0):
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
            out = b""
            try:
                out = qemu.stdout.read() or b""
            except Exception:
                pass
            raise RuntimeError(f"qemu exited early rc={qemu.returncode}: {out[-500:]!r}")
        time.sleep(0.03)
    raise RuntimeError(f"timed out waiting for socket {path}")


class Scenario:
    def __init__(self):
        self.qmp = connect(qmp_path)
        deadline = time.time() + 10.0
        while not os.path.exists(ser_raw_path):
            if time.time() > deadline:
                raise RuntimeError("serial log file did not appear")
            time.sleep(0.01)
        self.ser = open(ser_raw_path, "rb", buffering=0)
        self.qbuf = bytearray()
        self.qmp_read()  # greeting
        self.qmp_cmd("qmp_capabilities")
        self.lines = []
        self.buf = ""
        self.serial_log = bytearray()
        self.hits = {}
        self.keycaps = {}
        self.screen = None
        self.perf = []
        self.chat_states = []
        self.bench_lines = []
        self.config_lines = []
        self.screenshots = []
        self.evidence = []

    def qmp_read(self, timeout=10.0):
        self.qmp.settimeout(timeout)
        while b"\n" not in self.qbuf:
            chunk = self.qmp.recv(4096)
            if not chunk:
                raise RuntimeError("QMP socket closed")
            self.qbuf += chunk
        idx = self.qbuf.index(b"\n")
        line = bytes(self.qbuf[:idx])
        del self.qbuf[:idx + 1]
        return json.loads(line.decode("utf-8"))

    def qmp_cmd(self, execute, arguments=None):
        msg = {"execute": execute}
        if arguments is not None:
            msg["arguments"] = arguments
        self.qmp.sendall(json.dumps(msg).encode("utf-8") + b"\n")
        while True:
            reply = self.qmp_read()
            if "return" in reply:
                return reply["return"]
            if "error" in reply:
                raise RuntimeError(f"QMP {execute}: {reply['error']}")

    def handle_line(self, line):
        line = line.rstrip("\r")
        if not line:
            return
        if line.startswith("BMLLM: TUI screen="):
            self.screen = line.split("=", 1)[1].strip()
            self.hits = {}
        elif line.startswith("BMLLM: TUI HIT "):
            parts = line.split()
            if len(parts) == 8:
                name = parts[3]
                x, y, w, h = (int(v) for v in parts[4:8])
                self.hits[name] = (x, y, w, h)
        elif line.startswith("BMLLM: TUI KEYCAP "):
            parts = line.split()
            if len(parts) == 8:
                label = parts[3]
                x, y, w, h = (int(v) for v in parts[4:8])
                self.keycaps[label] = (x, y, w, h)
        elif line.startswith("BMLLM: TUI PERF "):
            try:
                payload = json.loads(line.split("BMLLM: TUI PERF ", 1)[1])
                self.perf.append(payload)
            except Exception:
                pass
        elif line.startswith("BMLLM: TUI CHAT state="):
            m = re.search(r"state=(\w+) ctx=(\d+) tokens=(\d+)", line)
            if m:
                self.chat_states.append(
                    {
                        "state": m.group(1),
                        "ctx_used": int(m.group(2)),
                        "tokens": int(m.group(3)),
                    }
                )
        elif line.startswith("BMLLM: TUI BENCH "):
            self.bench_lines.append(line.split("BMLLM: TUI BENCH ", 1)[1].strip())
        elif line.startswith("BMLLM: TUI CONFIG "):
            self.config_lines.append(line.split("BMLLM: TUI CONFIG ", 1)[1].strip())
        self.lines.append(line)

    def pump(self, duration=0.0):
        end = time.time() + duration
        while True:
            got = False
            while True:
                try:
                    data = self.ser.read(4096)
                except OSError:
                    data = b""
                if not data:
                    break
                got = True
                self.serial_log.extend(data)
                self.buf += data.decode("utf-8", "replace")
                while "\n" in self.buf:
                    line, self.buf = self.buf.split("\n", 1)
                    self.handle_line(line)
            rem = end - time.time()
            if duration <= 0 or rem <= 0:
                break
            if not got:
                time.sleep(min(0.005, rem))

    def mark(self):
        self.pump(0.0)
        return len(self.lines)

    def wait_line(self, predicate, timeout, start=0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            self.pump(0.02)
            for line in self.lines[start:]:
                if predicate(line):
                    return line
            if qemu.poll() is not None:
                raise RuntimeError(f"qemu exited rc={qemu.returncode}")
        raise RuntimeError(f"timeout waiting for serial line (start={start})")

    def wait_sub(self, sub, timeout, start=0):
        return self.wait_line(lambda l: sub in l, timeout, start)

    def wait_prefix(self, prefix, timeout, start=0):
        return self.wait_line(lambda l: l.strip().startswith(prefix), timeout, start)

    def wait_hit(self, name, timeout=15.0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            self.pump(0.01)
            if name in self.hits:
                return self.hits[name]
        raise RuntimeError(f"timeout waiting for hit {name}; screen={self.screen} hits={list(self.hits)}")

    def tablet_tap(self, px, py, hold=0.06):
        raw_x = max(0, min(32767, int(round(px * 32768 / W))))
        raw_y = max(0, min(32767, int(round(py * 32768 / H))))
        self.qmp_cmd(
            "input-send-event",
            {
                "events": [
                    {"type": "abs", "data": {"axis": "x", "value": raw_x}},
                    {"type": "abs", "data": {"axis": "y", "value": raw_y}},
                    {"type": "btn", "data": {"down": True, "button": "touch"}},
                ]
            },
        )
        time.sleep(hold)
        self.qmp_cmd(
            "input-send-event",
            {"events": [{"type": "btn", "data": {"down": False, "button": "touch"}}]},
        )
        time.sleep(0.05)

    def tap(self, px, py):
        self.tablet_tap(px, py)

    def tap_hit(self, name):
        x, y, w, h = self.wait_hit(name)
        self.tablet_tap(x + w // 2, y + h // 2)

    def wait_keycaps(self, timeout=15.0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            self.pump(0.01)
            if "ENTER" in self.keycaps and "SPACE" in self.keycaps:
                return
        raise RuntimeError("timeout waiting for virtual keyboard keycaps")

    def key(self, label):
        if label not in self.keycaps:
            self.wait_keycaps()
        if label not in self.keycaps:
            raise RuntimeError(f"keycap {label} missing")
        x, y, w, h = self.keycaps[label]
        self.tablet_tap(x + w // 2, y + h // 2)

    def type_text(self, text):
        for ch in text:
            if ch == " ":
                self.key("SPACE")
            else:
                self.key(ch)

    def screendump(self, name):
        path = os.path.join(shots, f"{res}-{name}.ppm")
        if os.path.exists(path):
            os.remove(path)
        self.qmp_cmd("stop")
        time.sleep(0.08)
        self.qmp_cmd("screendump", {"filename": path})
        self.qmp_cmd("cont")
        deadline = time.time() + 5.0
        while time.time() < deadline:
            if os.path.exists(path) and os.path.getsize(path) > 0:
                break
            time.sleep(0.03)
        if not os.path.exists(path) or os.path.getsize(path) == 0:
            raise RuntimeError(f"screendump failed {path}")
        with open(path, "rb") as f:
            magic = f.readline().strip()
            dims = f.readline().strip()
        if magic != b"P6":
            raise RuntimeError(f"unexpected screendump format {magic!r}")
        self.screenshots.append(
            {
                "name": os.path.basename(path).replace(".ppm", ".png"),
                "resolution": f"{W}x{H}",
                "ppm_dims": dims.decode(),
                "bytes": os.path.getsize(path),
            }
        )
        print(f"scenario[{res}]: wrote {path} ({dims.decode()})")

    def close(self):
        try:
            self.qmp_cmd("quit")
        except Exception:
            pass
        try:
            self.qmp.close()
        except Exception:
            pass
        try:
            self.ser.close()
        except Exception:
            pass


scenario = Scenario()
try:
    scenario.wait_sub("BMLLM: TUI HOME RENDERED", 120.0)
    scenario.wait_sub("BMLLM: TUI fb-config", 10.0)

    # 0. Config reconfiguration via Engine::reconfigure before chatting:
    #    reduce max new tokens to 32 (so multi-turn fits the 128 context),
    #    raise temperature (accepted), and try context 256 (rejected by model
    #    limit, previous config kept).
    scenario.tap_hit("nav_config")
    scenario.wait_sub("BMLLM: TUI screen=config", 15.0)
    def config_adjust(name):
        scenario.wait_hit(name)
        m = scenario.mark()
        scenario.tap_hit(name)
        line = scenario.wait_prefix("BMLLM: TUI CONFIG ", 15.0, start=m)
        return line.replace("BMLLM: TUI CONFIG ", "").strip()
    cfg_events = [
        config_adjust("config_adjust_5_-1"),
        config_adjust("config_adjust_5_-1"),
        config_adjust("config_adjust_0_1"),
    ]
    time.sleep(0.2)
    scenario.screendump("config-reconfigured")
    cfg_rejected = config_adjust("config_adjust_4_1")
    time.sleep(0.2)
    scenario.screendump("config-rejected")

    # 1. Boot to Chat.
    scenario.tap_hit("nav_chat")
    scenario.wait_sub("BMLLM: TUI screen=chat", 15.0)
    scenario.wait_keycaps()
    scenario.wait_hit("chat_send")
    time.sleep(0.2)
    scenario.screendump("chat-boot")

    # 2. Keyboard interaction: Shift becomes an active/pressed key, then
    #    types the first character and the rest of the prompt.
    scenario.key("SHIFT")
    time.sleep(0.15)
    scenario.screendump("keyboard-shift-active")
    time.sleep(0.35)
    scenario.key("o")  # consumes Shift -> uppercase O
    scenario.type_text("nce upon a time")
    mark = scenario.mark()
    scenario.key("ENTER")
    scenario.wait_line(
        lambda l: l.startswith("BMLLM: TUI tokens=") and "screen=chat" in l,
        60.0,
        start=mark,
    )
    scenario.screendump("chat-streaming")
    scenario.wait_prefix("BMLLM: TUI CHAT state=idle", 120.0, start=mark)
    idle1 = scenario.chat_states[-1]
    ctx1 = idle1["ctx_used"]
    tokens1 = idle1["tokens"]
    time.sleep(0.2)
    scenario.screendump("chat-first-turn-complete")

    # 3. Multi-turn conversation: second turn grows the committed context.
    mark = scenario.mark()
    scenario.type_text("tell me more")
    scenario.key("ENTER")
    scenario.wait_prefix("BMLLM: TUI CHAT state=idle", 120.0, start=mark)
    idle2 = scenario.chat_states[-1]
    ctx2 = idle2["ctx_used"]
    tokens2 = idle2["tokens"]
    if not ctx2 > ctx1:
        raise RuntimeError(f"multi-turn context did not grow: {ctx1} -> {ctx2}")
    time.sleep(0.2)
    scenario.screendump("chat-multi-turn")

    # Restore max new tokens to 64 for live telemetry/cancellation runs.
    scenario.tap_hit("nav_config")
    scenario.wait_sub("BMLLM: TUI screen=config", 15.0)
    cfg_events.append(config_adjust("config_adjust_5_1"))
    scenario.tap_hit("nav_chat")
    scenario.wait_sub("BMLLM: TUI screen=chat", 15.0)
    scenario.wait_keycaps()
    scenario.wait_hit("chat_send")

    # 4. Live telemetry on System during and after generation.
    mark = scenario.mark()
    scenario.type_text("explain arm neon")
    scenario.key("ENTER")
    scenario.wait_line(
        lambda l: l.startswith("BMLLM: TUI tokens=") and "screen=chat" in l,
        60.0,
        start=mark,
    )
    scenario.tap_hit("nav_system")
    scenario.wait_sub("BMLLM: TUI screen=system", 15.0)
    scenario.wait_hit("system_overview")
    time.sleep(0.25)
    scenario.screendump("system-live-telemetry")
    scenario.wait_prefix("BMLLM: TUI CHAT state=idle", 120.0, start=mark)
    time.sleep(0.8)
    scenario.screendump("system-after-generation")

    # 5. Cancellation via touch Stop.
    scenario.tap_hit("nav_chat")
    scenario.wait_sub("BMLLM: TUI screen=chat", 15.0)
    scenario.wait_hit("chat_send")
    mark = scenario.mark()
    scenario.type_text("once upon a time there was")
    scenario.key("ENTER")
    scenario.wait_line(
        lambda l: l.startswith("BMLLM: TUI tokens=") and "screen=chat" in l,
        60.0,
        start=mark,
    )
    time.sleep(0.05)
    scenario.tap_hit("chat_stop")
    scenario.wait_prefix("BMLLM: TUI CHAT state=idle", 30.0, start=mark)
    time.sleep(0.2)
    scenario.screendump("chat-cancelled")

    # 6. Real benchmark run: progress and result screen.
    scenario.tap_hit("nav_benchmark")
    scenario.wait_sub("BMLLM: TUI screen=benchmark", 15.0)
    scenario.wait_hit("bench_run")
    # Reduce measured reps from 3 to 1 if the row control is visible.
    try:
        scenario.wait_hit("bench_adjust_6_-1", 1.0)
        scenario.tap_hit("bench_adjust_6_-1")
        scenario.wait_hit("bench_adjust_6_-1", 1.0)
        scenario.tap_hit("bench_adjust_6_-1")
    except RuntimeError:
        pass
    bench_mark = scenario.mark()
    scenario.tap_hit("bench_run")
    scenario.wait_prefix("BMLLM: TUI BENCH running", 30.0, start=bench_mark)
    scenario.screendump("benchmark-progress")
    end_line = scenario.wait_line(
        lambda l: l.startswith("BMLLM: TUI BENCH finished")
        or l.startswith("BMLLM: TUI BENCH failed")
        or l.startswith("BMLLM: TUI BENCH cancelled"),
        180.0,
        start=bench_mark,
    )
    bench_result = end_line.split("BMLLM: TUI BENCH ", 1)[1].strip()
    scenario.wait_hit("bench_view")
    scenario.tap_hit("bench_view")
    time.sleep(0.25)
    scenario.screendump("benchmark-results")

    cfg1 = cfg_events[-2] if len(cfg_events) >= 2 else ""
    cfg2 = cfg_rejected

    data = {
        "schema": "phase14-ui-qemu-tui-scenario-v1",
        "evidence": "Emulated (QEMU virt, TCG; not physical hardware)",
        "timestamp_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "resolution": res,
        "framebuffer": {"width": W, "height": H},
        "model": os.path.basename(model_path),
        "git_commit": git_commit,
        "build_id": build_id,
        "command": command_record,
        "qemu_cmd": qemu_record_cmd,
        "screenshots": scenario.screenshots,
        "perf_records": scenario.perf,
        "chat_states": scenario.chat_states,
        "bench_status_events": scenario.bench_lines,
        "bench_final": bench_result,
        "config_events": scenario.config_lines,
        "config_reconfigured": cfg1,
        "config_rejected": cfg2,
        "config_event_sequence": cfg_events,
        "multi_turn": {"ctx_turn1": ctx1, "tokens_turn1": tokens1, "ctx_turn2": ctx2, "tokens_turn2": tokens2},
    }
    with open(raw_json, "w", encoding="utf-8") as f:
        json.dump(data, f, indent=2)
        f.write("\n")
    with open(serial_log_path, "wb") as f:
        f.write(scenario.serial_log)
    print(f"scenario[{res}]: wrote {raw_json}")
    scenario.close()
except Exception:
    try:
        with open(serial_log_path, "wb") as f:
            f.write(scenario.serial_log)
        print(scenario.serial_log.decode("utf-8", "replace")[-3000:], file=sys.stderr)
    except Exception:
        pass
    raise
finally:
    try:
        scenario.close()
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

if not os.path.exists(raw_json):
    sys.exit(1)
PY
    python3 tools/ppm2png.py "$shots"/*.ppm --out-dir "$png_dir"
done
echo "qemu-tui-scenario: PASS"
