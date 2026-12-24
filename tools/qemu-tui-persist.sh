#!/usr/bin/env bash
# Phase 17 E acceptance: scripted QEMU TUI scenario over a FAT32 virtio-blk
# disk image. Boot 1 selects the disk model through the Models screen (verify +
# two-tap confirm), lowers max new tokens to 16, chats one short turn, then
# shuts down. Boot 2 uses the same disk image and asserts the persisted model
# selection and conversation were restored by the kernel/TUI.
#
# EMULATED (QEMU virt TCG; not physical hardware). Never touches a real disk.
# usage: tools/qemu-tui-persist.sh
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if ! command -v qemu-system-aarch64 >/dev/null 2>&1; then
    echo "SKIP: qemu-system-aarch64 not found"
    exit 0
fi

disk_model="${BMLLM_DISK_MODEL:-models/smollm2-135m-q4_0.gguf}"
embed_model="${BMLLM_MODEL_PATH:-models/stories15M-q4_0.gguf}"
if [ ! -f "$disk_model" ] || [ ! -f "$embed_model" ]; then
    echo "SKIP: missing model files ($disk_model or $embed_model); run tools/models/fetch.sh"
    exit 0
fi
export BMLLM_MODEL_PATH="$embed_model"

work="$root/target/qemu-tui-persist"
rm -rf "$work"
mkdir -p "$work"
sha="$work/smollm2.gguf.sha256"
if command -v sha256sum >/dev/null; then
    sum=$(sha256sum "$disk_model" | awk '{print $1}')
else
    sum=$(shasum -a 256 "$disk_model" | awk '{print $1}')
fi
printf '%s  models/smollm2.gguf\n' "$sum" > "$sha"
image="$work/disk.raw"
tools/mkdisk.sh "$image" --size-mib 128 \
    --add "$disk_model" models/smollm2.gguf \
    --add "$sha" models/smollm2.gguf.sha256 >/dev/null

img=$(kernel/mkimage.sh --features embed-model | tail -n 1)
case "$img" in
    /*) img_abs="$img" ;;
    *) img_abs="$root/$img" ;;
esac

python3 - "$img_abs" "$image" "$work" "$root" "$sum" <<'PY'
import json
import os
import re
import select
import socket
import subprocess
import sys
import tempfile
import time

img, image, work, root, disk_sha = sys.argv[1:6]
W, H = 1024, 768
serial_lines = []
summary = {"schema": "phase17-tui-persist-scenario-v1", "evidence": "Emulated (QEMU virt, TCG; not physical hardware)", "boots": []}


def sanitize(value):
    value = value.replace(root + "/", "")
    if value == root:
        value = "."
    return value


def qemu_cmd(serial_path, qmp_path):
    return [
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
        "-drive", f"if=none,file={image},format=raw,id=d0",
        "-device", "virtio-blk-device,drive=d0",
        "-kernel", img,
        "-append", f"bmllm.mode=tui bmllm.thermal=allow-nosensor bmllm.fb={W}x{H}",
        "-serial", f"file:{serial_path}",
        "-qmp", f"unix:{qmp_path},server=on,wait=off",
        "-monitor", "none",
    ]


class Boot:
    def __init__(self, boot_index, timeout=180.0):
        self.boot_index = boot_index
        self.tmp = tempfile.mkdtemp(prefix=f"bmllm-tui-persist-boot{boot_index}-")
        self.serial_path = os.path.join(work, f"boot{boot_index}-serial.log")
        self.qmp_path = os.path.join(self.tmp, "qmp.sock")
        self.cmd = qemu_cmd(self.serial_path, self.qmp_path)
        self.qemu = subprocess.Popen(
            self.cmd,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
        )
        self.qmp = self.connect(self.qmp_path, timeout)
        deadline = time.time() + 10.0
        while not os.path.exists(self.serial_path):
            if time.time() > deadline:
                raise RuntimeError("serial log file did not appear")
            time.sleep(0.01)
        self.ser = open(self.serial_path, "rb", buffering=0)
        self.qbuf = bytearray()
        self.qmp_read()
        self.qmp_cmd("qmp_capabilities")
        self.lines = []
        self.buf = ""
        self.serial_log = bytearray()
        self.hits = {}
        self.keycaps = {}
        self.screen = None
        self.screenshots = []

    def connect(self, path, timeout=60.0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            if os.path.exists(path):
                try:
                    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                    s.connect(path)
                    return s
                except OSError:
                    pass
            if self.qemu.poll() is not None:
                out = b""
                try:
                    out = self.qemu.stdout.read() or b""
                except Exception:
                    pass
                raise RuntimeError(f"qemu exited early rc={self.qemu.returncode}: {out[-800:]!r}")
            time.sleep(0.03)
        raise RuntimeError(f"timed out waiting for socket {path}")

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
                self.hits[name] = tuple(int(v) for v in parts[4:8])
        elif line.startswith("BMLLM: TUI KEYCAP "):
            parts = line.split()
            if len(parts) == 8:
                self.keycaps[parts[3]] = tuple(int(v) for v in parts[4:8])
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

    def wait_line(self, predicate, timeout, start=0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            self.pump(0.02)
            for line in self.lines[start:]:
                if predicate(line):
                    return line
            if self.qemu.poll() is not None:
                raise RuntimeError(f"qemu exited rc={self.qemu.returncode}")
        raise RuntimeError(f"timeout waiting for serial line (start={start})")

    def wait_sub(self, sub, timeout, start=0):
        return self.wait_line(lambda l: sub in l, timeout, start)

    def wait_prefix(self, prefix, timeout, start=0):
        return self.wait_line(lambda l: l.strip().startswith(prefix), timeout, start)

    def wait_hit(self, name, timeout=20.0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            self.pump(0.01)
            if name in self.hits:
                return self.hits[name]
        raise RuntimeError(f"timeout waiting for hit {name}; hits={list(self.hits)}")

    def tablet_tap(self, px, py, hold=0.06):
        raw_x = max(0, min(32767, int(round(px * 32768 / W))))
        raw_y = max(0, min(32767, int(round(py * 32768 / H))))
        self.qmp_cmd("input-send-event", {"events": [
            {"type": "abs", "data": {"axis": "x", "value": raw_x}},
            {"type": "abs", "data": {"axis": "y", "value": raw_y}},
            {"type": "btn", "data": {"down": True, "button": "touch"}},
        ]})
        time.sleep(hold)
        self.qmp_cmd("input-send-event", {"events": [
            {"type": "btn", "data": {"down": False, "button": "touch"}},
        ]})
        time.sleep(0.05)

    def tap_hit(self, name):
        x, y, w, h = self.wait_hit(name)
        self.tablet_tap(x + w // 2, y + h // 2)

    def wait_keycaps(self, timeout=20.0):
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
        path = os.path.join(work, f"boot{self.boot_index}-{name}.ppm")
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
        self.screenshots.append(os.path.basename(path))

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
        try:
            self.qemu.wait(timeout=5)
        except Exception:
            self.qemu.terminate()
            try:
                self.qemu.wait(timeout=5)
            except Exception:
                self.qemu.kill()


boot1 = None
boot2 = None
try:
    # ---------------- boot 1: select disk model, chat, save ----------------
    boot1 = Boot(1)
    boot1.wait_sub("BMLLM: TUI HOME RENDERED", 180.0)
    restore1 = boot1.wait_prefix("BMLLM: TUI RESTORE ", 10.0)
    if "storage=present" not in restore1:
        raise RuntimeError(f"first boot did not report storage=present: {restore1}")
    bootline1 = boot1.wait_prefix("BMLLM: TUI MODEL boot ", 10.0)
    if "via=fallback" not in bootline1:
        raise RuntimeError(f"first boot should fall back to embedded model: {bootline1}")

    # Lower max new tokens to 16 (64 -> 32 -> 16) so the disk-model turn is
    # bounded in this TCG scenario; the setting is persisted too.
    boot1.tap_hit("nav_config")
    boot1.wait_sub("BMLLM: TUI screen=config", 15.0)
    for _ in range(2):
        boot1.tap_hit("config_adjust_5_-1")
        time.sleep(0.15)
    boot1.tap_hit("nav_system")
    boot1.wait_sub("BMLLM: TUI screen=system", 15.0)
    boot1.tap_hit("system_models")
    list_line = boot1.wait_prefix("BMLLM: TUI MODEL list ", 20.0)
    if "entries=2" not in list_line or "disk=present" not in list_line:
        raise RuntimeError(f"expected embedded + disk model entries: {list_line}")
    boot1.wait_hit("model_row_1")
    boot1.tap_hit("model_row_1")
    time.sleep(0.2)
    boot1.tap_hit("model_inspect")
    inspect_line = boot1.wait_prefix("BMLLM: TUI MODEL inspect id=1 ", 20.0)
    if "name=models/smollm2.gguf" not in inspect_line or "supported=true" not in inspect_line:
        raise RuntimeError(f"unexpected inspect line: {inspect_line}")
    boot1.screendump("models-detail")
    boot1.tap_hit("model_verify")
    verify_line = boot1.wait_prefix("BMLLM: TUI MODEL verify id=1 ", 120.0)
    if "integrity=verified" not in verify_line or disk_sha not in verify_line:
        raise RuntimeError(f"disk model verify failed: {verify_line}")
    boot1.tap_hit("model_select")
    time.sleep(0.2)
    boot1.tap_hit("model_select")
    select_line = boot1.wait_prefix("BMLLM: TUI MODEL selected id=models/smollm2.gguf ", 180.0)
    if "source=disk" not in select_line:
        raise RuntimeError(f"disk model select failed: {select_line}")
    boot1.screendump("models-selected")

    # Chat one short turn with the selected disk model.
    boot1.tap_hit("nav_chat")
    boot1.wait_sub("BMLLM: TUI screen=chat", 15.0)
    boot1.wait_keycaps()
    boot1.wait_hit("chat_send")
    time.sleep(0.2)
    mark = len(boot1.lines)
    boot1.type_text("hi")
    boot1.key("ENTER")
    idle_line = boot1.wait_prefix("BMLLM: TUI CHAT state=idle", 180.0, start=mark)
    boot1.screendump("chat-disk-model")
    turn1 = {"idle": idle_line, "restore": restore1, "boot": bootline1, "list": list_line, "inspect": inspect_line, "verify": verify_line, "select": select_line}
    summary["boots"].append({"boot": 1, "result": turn1, "screenshots": boot1.screenshots})
    with open(os.path.join(work, "boot1-serial.log"), "wb") as f:
        f.write(boot1.serial_log)
    boot1.close()

    # ---------------- boot 2: same image, restored selection + chat --------
    boot2 = Boot(2)
    boot2.wait_sub("BMLLM: TUI HOME RENDERED", 180.0)
    restore2 = boot2.wait_prefix("BMLLM: TUI RESTORE ", 10.0)
    for needle in (
        "storage=present",
        "model=models/smollm2.gguf",
        "model_restored=true",
        "turns=2",
    ):
        if needle not in restore2:
            raise RuntimeError(f"second boot restore missing {needle!r}: {restore2}")
    bootline2 = boot2.wait_prefix("BMLLM: TUI MODEL boot id=models/smollm2.gguf ", 150.0)
    if "via=restored" not in bootline2 or "source=disk" not in bootline2:
        raise RuntimeError(f"second boot did not restart with restored disk model: {bootline2}")
    boot2.tap_hit("nav_chat")
    boot2.wait_sub("BMLLM: TUI screen=chat", 15.0)
    time.sleep(0.3)
    boot2.screendump("restored-chat")
    # The saved chat goes on from its own tokens: the context holds both turns.
    boot2.tap_hit("nav_history")
    boot2.wait_sub("BMLLM: TUI screen=history", 15.0)
    boot2.wait_hit("history_open_1")
    boot2.screendump("history")
    boot2.tap_hit("history_open_1")
    boot2.wait_hit("chat_send")
    boot2.wait_keycaps()
    time.sleep(0.2)
    mark = len(boot2.lines)
    boot2.type_text("more")
    boot2.key("ENTER")
    continued = boot2.wait_prefix("BMLLM: TUI CHAT state=idle", 180.0, start=mark)
    before, after = (int(re.search(r"ctx=(\d+)", line).group(1)) for line in (idle_line, continued))
    if after <= before:
        raise RuntimeError(f"the restored chat did not continue: {before} -> {after}")
    boot2.screendump("continued-chat")
    summary["boots"].append({"boot": 2, "result": {"restore": restore2, "boot": bootline2, "continued": continued}, "screenshots": boot2.screenshots})
    with open(os.path.join(work, "boot2-serial.log"), "wb") as f:
        f.write(boot2.serial_log)
    boot2.close()

    with open(os.path.join(work, "summary.json"), "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2)
        f.write("\n")
    print("qemu-tui-persist: PASS")
    print(f"boot1 {restore1}")
    print(f"boot2 {restore2}")
    print(bootline2)
except Exception:
    for i, b in enumerate((boot1, boot2), start=1):
        if b is not None:
            try:
                with open(os.path.join(work, f"boot{b.boot_index}-serial-failure.log"), "wb") as f:
                    f.write(b.serial_log)
            except Exception:
                pass
            try:
                b.close()
            except Exception:
                pass
    raise
finally:
    for b in (boot1, boot2):
        if b is not None:
            try:
                b.close()
            except Exception:
                pass
PY
echo "qemu-tui-persist: evidence under target/qemu-tui-persist/"
