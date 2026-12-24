#!/usr/bin/env bash
# LFM3-Omni-2B text in QEMU (EMULATED): loads the 1.0 GB file from a FAT32 disk
# with its SHA-256 checked, requires the prompt and generated tokens of case 3
# of tests/vectors/lfm3-omni-2b-q4_0.json, and runs one chat turn. Two boots at
# the same time; `-icount shift=0` as in tools/qemu-qwen35.sh.
# usage: tools/qemu-lfm3.sh   SKIPs without the model or qemu.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v qemu-system-aarch64 >/dev/null || { echo "SKIP: qemu-system-aarch64 not found"; exit 0; }
model="${BMLLM_LFM3_MODEL:-models/lfm3/LFM3-Omni-2B-Q4_0.gguf}"
[ -f "$model" ] || { echo "SKIP: $model missing"; exit 0; }
work="$PWD/target/qemu-lfm3"
mkdir -p "$work"
printf '%s  lfm3.gguf\n' "$(shasum -a 256 "$model" | awk '{print $1}')" > "$work/sha256"
tools/mkdisk.sh "$work/disk.raw" --size-mib 1200 \
  --add "$model" models/lfm3.gguf --add "$work/sha256" models/lfm3.gguf.sha256 >/dev/null
export BMLLM_MODEL_PATH="${BMLLM_EMBED_MODEL:-models/stories15M-q4_0.gguf}"
img=$(kernel/mkimage.sh --features embed-model | tail -n 1)
python3 - "$work" "$img" "${BMLLM_QEMU_TIMEOUT:-900}" <<'PY'
import json, re, subprocess, sys, threading, time
work, img, timeout = sys.argv[1], sys.argv[2], float(sys.argv[3])

def boot(name, args, end, typed=None):
    p = subprocess.Popen(
        ["qemu-system-aarch64", "-M", "virt,gic-version=3", "-cpu", "cortex-a76", "-smp", "4",
         "-m", "4G", "-nographic", "-icount", "shift=0", "-kernel", img,
         "-append", "bmllm.thermal=allow-nosensor bmllm.model=models/lfm3.gguf " + args,
         "-global", "virtio-mmio.force-legacy=false",
         "-drive", f"if=none,file={work}/disk.raw,format=raw,id=d0,readonly=on",
         "-device", "virtio-blk-device,drive=d0"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    watchdog = threading.Timer(timeout, p.kill)
    watchdog.start()
    t0, out = time.monotonic(), b""
    while chunk := p.stdout.read1(65536):
        out += chunk
        if typed and b"you> " in out:
            p.stdin.write(typed)
            p.stdin.flush()
            typed = None
        if re.search(end, out):
            break
    watchdog.cancel()
    p.kill()
    open(f"{work}/{name}.log", "wb").write(out)
    logs[name] = (out.decode("utf-8", "replace"), time.monotonic() - t0)

logs = {}
runs = [
    ("infer", "bmllm.mode=infer bmllm.prompt=fox bmllm.tokens=16", rb"INFER (PASS|FAIL)[^\n]*\n"),
    ("chat", "bmllm.mode=chat bmllm.temp=0 bmllm.reply=24 bmllm.ctx=1024",
     rb"CHAT (turn |FAIL|refused)[^\n]*\n", b"What is the capital of France?\r"),
]
threads = [threading.Thread(target=boot, args=r) for r in runs]
[t.start() for t in threads]
[t.join() for t in threads]

bad = []
def need(ok, what):
    if not ok:
        bad.append(what)

for name, (text, took) in logs.items():
    need(re.search(r"MODEL_SOURCE file path=models/lfm3.gguf .*integrity=verified", text), f"{name}: not loaded and verified")
text, took = logs["infer"]
case = json.load(open("tests/vectors/lfm3-omni-2b-q4_0.json"))["cases"][3]
ids = lambda tag: [int(x) for x in (re.findall(rf"BMLLM: {tag} ([0-9,]+)", text) or ["0"])[-1].split(",")]
need("BMLLM: INFER PASS" in text, "infer: no PASS")
need(ids("PROMPT_TOKENS") == case["prompt_tokens"], f"infer: prompt {ids('PROMPT_TOKENS')}")
need(ids("TOKENS") == case["generated"][:16], f"infer: tokens {ids('TOKENS')}, expected {case['generated'][:16]}")
print(f"infer: {len(ids('TOKENS'))} tokens, {took:.0f} s")
text, took = logs["chat"]
turn = re.search(r"CHAT turn prompt=(\d+) reply=(\d+) stop=(\w+)", text)
reply = re.search(r"bot> (.*?)\r?\n", text)
need(re.search(r"CHAT ready .*template=lfm3", text), "chat: template")
need(turn and turn[1] == "18" and turn[3] in ("eot", "limit"), f"chat: {turn and turn[0]}")
need(reply and "Paris" in reply[1], "chat: reply")
print(f"chat: {turn and turn[0]}: {reply and reply[1]!r}, {took:.0f} s")
for b in bad:
    print("FAIL", b)
if bad:
    sys.exit(1)
print("qemu-lfm3: PASS (EMULATED)")
PY
