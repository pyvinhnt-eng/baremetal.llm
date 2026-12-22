#!/usr/bin/env bash
# Phase 19 Qwen3.5 QEMU acceptance (EMULATED): load
# models/qwen3.5-0.8b-q4_0.gguf from a FAT32 virtio-blk disk image, verify
# its SHA-256 sidecar, and require the prompt tokens and generated token ids
# to match tests/vectors/qwen3.5-0.8b-q4_0.json case 1 ("The quick brown fox
# jumps over the lazy dog.", 64 greedy tokens). Then run one scripted greedy
# chat turn ("What is the capital of France?") and require a non-empty UTF-8
# reply that stops on <|im_end|> or the reply limit.
#
# Every boot uses `-icount shift=0`: the guest clock advances one nanosecond
# per executed guest instruction (and in real time while the guest idles), so
# the unchanged 30 s no-sensor time budget of the kernel's thermal policy
# counts guest work, not host wall-clock time. Without it the stage failed
# whenever other host load slowed TCG (owner decision 2026-12-19; evidence
# benchmarks/results/emulated/phase20-qemu/icount/). Kernel thermal policy
# and real-hardware budgets are unchanged.
#
# usage: tools/qemu-qwen35.sh   (EMULATED; needs qemu-system-aarch64)
# SKIPs if the model file (or qemu) is absent.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
command -v qemu-system-aarch64 >/dev/null || { echo "SKIP: qemu-system-aarch64 not found"; exit 0; }
disk_model="${BMLLM_QWEN35_MODEL:-models/qwen3.5-0.8b-q4_0.gguf}"
vector="tests/vectors/qwen3.5-0.8b-q4_0.json"
[ -f "$disk_model" ] || { echo "SKIP: $disk_model missing"; exit 0; }
[ -f "$vector" ] || { echo "SKIP: $vector missing"; exit 0; }

work="$root/target/qemu-qwen35"
rm -rf "$work"
mkdir -p "$work"
sha="$work/model.gguf.sha256"
if command -v sha256sum >/dev/null; then sum=$(sha256sum "$disk_model" | awk '{print $1}'); else sum=$(shasum -a 256 "$disk_model" | awk '{print $1}'); fi
printf '%s  qwen.gguf\n' "$sum" > "$sha"
image="$work/disk.raw"
echo "qemu-qwen35: building 600 MiB FAT32 disk with $disk_model"
tools/mkdisk.sh "$image" --size-mib 600 \
  --add "$disk_model" models/qwen.gguf \
  --add "$sha" models/qwen.gguf.sha256 >/dev/null

export BMLLM_MODEL_PATH="${BMLLM_EMBED_MODEL:-models/stories15M-q4_0.gguf}"
img=$(kernel/mkimage.sh --features embed-model | tail -n 1)
log="$work/qemu.log"

args="bmllm.mode=infer bmllm.thermal=allow-nosensor bmllm.prompt=fox bmllm.model=models/qwen.gguf"
timeout_s="${BMLLM_QEMU_TIMEOUT:-900}"
python3 - "$log" "$timeout_s" "$image" "$img" "$args" <<'PY'
import subprocess, sys, time
log_path, timeout, image, img, args = sys.argv[1:6]
cmd = [
    "qemu-system-aarch64", "-M", "virt,gic-version=3", "-cpu", "cortex-a76",
    "-smp", "4", "-m", "4G", "-nographic", "-icount", "shift=0",
    "-kernel", img, "-append", args,
    "-global", "virtio-mmio.force-legacy=false",
    "-drive", f"if=none,file={image},format=raw,id=d0",
    "-device", "virtio-blk-device,drive=d0",
]
t0 = time.monotonic()
try:
    r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, timeout=float(timeout))
    out = r.stdout + r.stderr
    rc = r.returncode
except subprocess.TimeoutExpired as e:
    out = (e.stdout or b"") + (e.stderr or b"")
    rc = 124
elapsed = time.monotonic() - t0
open(log_path, "wb").write(out)
open(log_path + ".elapsed", "w").write(f"{elapsed:.1f} {rc}\n")
PY
read -r elapsed rc < "$log.elapsed"
if ! grep -a -q "MODEL_SOURCE file path=models/qwen.gguf .*integrity=verified" "$log"; then
  echo "FAIL: qwen35 model was not loaded and verified from disk (see $log; elapsed ${elapsed}s rc $rc)"
  grep -a "MODEL_SOURCE" "$log" || tail -n 40 "$log" || true
  exit 1
fi
if ! grep -a -q "BMLLM: INFER PASS" "$log"; then
  echo "FAIL: missing BMLLM: INFER PASS (see $log; elapsed ${elapsed}s rc $rc)"
  tail -n 40 "$log" || true
  exit 1
fi
grep -a "MODEL_SOURCE" "$log"
python3 - "$log" "$vector" "$elapsed" <<'PY'
import json, re, sys
log_path, vec_path, elapsed = sys.argv[1:4]
text = open(log_path, "rb").read().decode("utf-8", "replace")
vec = json.load(open(vec_path))["cases"][1]
def last(tag):
    hits = re.findall(r"BMLLM: " + tag + r" ([0-9,]+)", text)
    return [int(x) for x in hits[-1].split(",")] if hits else None
prompt, gen = last("PROMPT_TOKENS"), last("TOKENS")
ok = True
if prompt != vec["prompt_tokens"]:
    print(f"FAIL prompt tokens: got {prompt} expected {vec['prompt_tokens']}")
    ok = False
if gen is None:
    print("FAIL: no TOKENS line in log")
    ok = False
else:
    ref = vec["generated"]
    n = len(gen)
    div = next((i for i, (a, b) in enumerate(zip(gen, ref)) if a != b), None)
    if div is not None:
        print(f"FAIL generated tokens diverge at {div}: got {gen[div]} expected {ref[div]}")
        ok = False
    elif n < min(32, len(ref)):
        print(f"FAIL only {n} generated tokens (need at least {min(32, len(ref))})")
        ok = False
    if ok:
        print(f"qwen35 tokens: prompt={len(prompt)} generated={n} first-{n} exact match to vector case 1")
for line in text.splitlines():
    if line.startswith(("BMLLM: TIMINGS ", "BMLLM: MODEL ", "BMLLM: INFER PASS")):
        print(line)
if not ok:
    sys.exit(1)
print(f"qemu-qwen35: PASS (EMULATED, {elapsed}s wall, integrity=verified, {len(gen)} tokens exact)")
PY

# One scripted greedy chat turn over the PL011 console ("you> " prompt input).
chat_log="$work/chat.log"
chat_timeout_s="${BMLLM_QEMU_CHAT_TIMEOUT:-$timeout_s}"
python3 - "$chat_log" "$chat_timeout_s" "$image" "$img" <<'PY'
import os, select, subprocess, sys, time
log_path, timeout, image, img = sys.argv[1:5]
args = (
    "bmllm.mode=chat bmllm.thermal=allow-nosensor "
    "bmllm.model=models/qwen.gguf bmllm.temp=0 bmllm.reply=32 bmllm.ctx=1024"
)
cmd = [
    "qemu-system-aarch64", "-M", "virt,gic-version=3", "-cpu", "cortex-a76",
    "-smp", "4", "-m", "4G", "-nographic", "-icount", "shift=0",
    "-kernel", img, "-append", args,
    "-global", "virtio-mmio.force-legacy=false",
    "-drive", f"if=none,file={image},format=raw,id=d0",
    "-device", "virtio-blk-device,drive=d0",
]
proc = subprocess.Popen(
    cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT
)
out = bytearray()
t0 = time.monotonic()
sent = False
rc = 124
try:
    while time.monotonic() - t0 < float(timeout):
        r, _, _ = select.select([proc.stdout], [], [], 0.5)
        if r:
            chunk = os.read(proc.stdout.fileno(), 65536)
            if not chunk:
                break
            out.extend(chunk)
            if not sent and b"you> " in out:
                proc.stdin.write(b"What is the capital of France?\r")
                proc.stdin.flush()
                sent = True
            idx = out.find(b"BMLLM: CHAT turn ")
            if idx != -1 and b"\n" in out[idx:]:
                rc = 0
                break
        elif proc.poll() is not None:
            rc = proc.returncode
            break
finally:
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
    try:
        proc.stdin.close()
    except Exception:
        pass
elapsed = time.monotonic() - t0
open(log_path, "wb").write(out)
open(log_path + ".elapsed", "w").write(f"{elapsed:.1f} {rc}\n")
PY
read -r chat_elapsed chat_rc < "$chat_log.elapsed"
if ! grep -a -q "MODEL_SOURCE file path=models/qwen.gguf .*integrity=verified" "$chat_log"; then
  echo "FAIL: chat qwen35 model was not loaded and verified from disk (see $chat_log; elapsed ${chat_elapsed}s rc $chat_rc)"
  tail -n 40 "$chat_log" || true
  exit 1
fi
if ! grep -a -q "BMLLM: CHAT ready .*template=qwen35" "$chat_log"; then
  echo "FAIL: chat did not report the qwen35 template (see $chat_log)"
  grep -a "CHAT ready" "$chat_log" || tail -n 40 "$chat_log" || true
  exit 1
fi
python3 - "$chat_log" "$chat_elapsed" "$chat_rc" <<'PY'
import re, sys
log_path, elapsed, rc = sys.argv[1:4]
text_bytes = open(log_path, "rb").read()
ok = True
if rc != "0":
    print(f"FAIL: chat QEMU run did not reach CHAT turn (rc={rc}, see {log_path})")
    ok = False
if b"What is the capital of France?" not in text_bytes:
    print("FAIL: scripted chat prompt was not sent")
    ok = False
m = re.search(rb"BMLLM: CHAT turn prompt=(\d+) reply=(\d+) stop=(\w+)", text_bytes)
reply_text = None
if not m:
    print("FAIL: missing BMLLM: CHAT turn line")
    ok = False
else:
    prompt_n, reply_n, stop = int(m.group(1)), int(m.group(2)), m.group(3).decode()
    bpos = text_bytes.find(b"bot> ")
    tpos = text_bytes.find(b"BMLLM: CHAT turn ", bpos)
    if bpos == -1 or tpos == -1:
        print("FAIL: could not locate bot reply in chat log")
        ok = False
    else:
        # Keep streamed reply bytes only; stop before trailing kernel log
        # lines (e.g. BMLLM: THERMAL summary) printed after generation.
        reply_buf = bytearray()
        for line in text_bytes[bpos + len(b"bot> "):tpos].splitlines(keepends=True):
            if line.startswith(b"BMLLM: "):
                break
            reply_buf.extend(line)
        reply_bytes = bytes(reply_buf).rstrip(b"\r\n")
        if not reply_bytes:
            print("FAIL: empty chat reply")
            ok = False
        try:
            reply_text = reply_bytes.decode("utf-8")
        except UnicodeDecodeError as e:
            print(f"FAIL: chat reply is not valid UTF-8: {e}")
            ok = False
    if reply_n <= 0:
        print(f"FAIL: reply token count is {reply_n}")
        ok = False
    if stop not in ("eot", "limit"):
        print(f"FAIL: chat stopped on stop={stop} (expected eot or limit)")
        ok = False
    if not ok:
        tail = text_bytes.decode("utf-8", "replace")[-2000:]
        print(tail)
    else:
        print(f"qemu-qwen35: chat reply (stop={stop}, reply_tokens={reply_n}, prompt_tokens={prompt_n}): {reply_text}")
if not ok:
    sys.exit(1)
print(f"qemu-qwen35: CHAT PASS (EMULATED, {elapsed}s wall, reply non-empty UTF-8)")
PY

# Thinking mode, separate boot (the no-sensor thermal policy admits one
# bounded turn per boot: 256 tokens / 30 s). Under TCG the 30 s budget ends
# the turn inside the reasoning, so this stage checks the plumbing only:
# `bmllm.think=on` is reported, reasoning streams after "think> ", and the
# turn line counts reasoning tokens. Reasoning/answer token parity is a host
# test (`qwen35_thinking_turn_matches_llama_cpp`).
think_log="$work/chat-think.log"
python3 - "$think_log" "$chat_timeout_s" "$image" "$img" <<'PY'
import os, select, subprocess, sys, time
log_path, timeout, image, img = sys.argv[1:5]
args = (
    "bmllm.mode=chat bmllm.thermal=allow-nosensor bmllm.think=on "
    "bmllm.model=models/qwen.gguf bmllm.temp=0 bmllm.think_reply=48 bmllm.ctx=1024"
)
cmd = [
    "qemu-system-aarch64", "-M", "virt,gic-version=3", "-cpu", "cortex-a76",
    "-smp", "4", "-m", "4G", "-nographic", "-icount", "shift=0",
    "-kernel", img, "-append", args,
    "-global", "virtio-mmio.force-legacy=false",
    "-drive", f"if=none,file={image},format=raw,id=d0",
    "-device", "virtio-blk-device,drive=d0",
]
proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
out = bytearray()
t0 = time.monotonic()
sent = False
hist_sent = False
rc = 124
try:
    while time.monotonic() - t0 < float(timeout):
        r, _, _ = select.select([proc.stdout], [], [], 0.5)
        if r:
            chunk = os.read(proc.stdout.fileno(), 65536)
            if not chunk:
                break
            out.extend(chunk)
            # Phase 20 D3: switch the history policy first (commands do not
            # use the per-boot thermal turn), then send the turn.
            if not hist_sent and b"you> " in out:
                proc.stdin.write(b"/history template\r")
                proc.stdin.flush()
                hist_sent = True
            if not sent and b"BMLLM: CHAT history=template" in out and out.count(b"you> ") >= 2:
                proc.stdin.write(b"What is 2+3?\r")
                proc.stdin.flush()
                sent = True
            idx = out.find(b"BMLLM: CHAT turn ")
            if idx != -1 and b"\n" in out[idx:]:
                rc = 0
                break
        elif proc.poll() is not None:
            rc = proc.returncode
            break
finally:
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
elapsed = time.monotonic() - t0
open(log_path, "wb").write(out)
text = bytes(out)
ok = rc == 0
if b"think=on" not in text.split(b"BMLLM: CHAT ready", 1)[-1].split(b"\n", 1)[0]:
    print("FAIL: CHAT ready line does not report think=on")
    ok = False
import re
if b"history=generated" not in text.split(b"BMLLM: CHAT ready", 1)[-1].split(b"\n", 1)[0]:
    print("FAIL: CHAT ready line does not report history=generated")
    ok = False
if b"BMLLM: CHAT history=template" not in text:
    print("FAIL: /history template was not acknowledged")
    ok = False
m = re.search(rb"BMLLM: CHAT turn prompt=(\d+) reply=(\d+) stop=(\w+).* think=(\d+) replay=0", text)
if not m:
    print(f"FAIL: thinking turn did not finish (rc={rc}, see {log_path})")
    ok = False
else:
    prompt_n, reply_n, stop, think_n = int(m.group(1)), int(m.group(2)), m.group(3).decode(), int(m.group(4))
    tpos = text.find(b"think> ")
    reasoning = text[tpos + 7:m.start()].split(b"\nBMLLM: ")[0].decode("utf-8", "replace").strip() if tpos != -1 else ""
    if prompt_n != 17:
        print(f"FAIL: thinking prompt is {prompt_n} tokens, expected 17 (llama.cpp header)")
        ok = False
    if tpos == -1 or think_n <= 0 or not reasoning:
        print(f"FAIL: no reasoning streamed (think={think_n})")
        ok = False
    if stop not in ("eot", "limit", "thermal"):
        print(f"FAIL: unexpected stop={stop}")
        ok = False
    if ok:
        print(f"qemu-qwen35: thinking turn stop={stop} reply_tokens={reply_n} reasoning_tokens={think_n}: {reasoning[:200]!r}")
if not ok:
    print(text.decode("utf-8", "replace")[-2000:])
    sys.exit(1)
print(f"qemu-qwen35: THINK PASS (EMULATED, {elapsed:.1f}s wall, reasoning streamed)")
PY
