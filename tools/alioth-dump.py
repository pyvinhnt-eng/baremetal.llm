#!/usr/bin/env python3
"""Copy one slot's stock Android boot image off the POCO F3 (read-only).

RAM-boots IMG (built with `bmllm.ufs=dump-boot_a|dump-boot_b`) with
`fastboot boot` only, then requests the image from the bare-metal kernel over
USB serial in CRC-checked chunks (see platform/alioth/src/ufs_dump.rs).
Nothing is flashed or written on the phone. Afterwards the kernel continues
booting; send `reboot` (done here) to return to Android.

usage: tools/alioth-dump.py IMG OUT.img [--serial SERIAL]
       (or set ANDROID_SERIAL; there is no built-in serial default)
"""
import base64, binascii, glob, hashlib, json, os, select, subprocess, sys, time

import device_guard

def sh(*a, **k):
    return subprocess.run(a, capture_output=True, text=True, **k)

def wait(pred, secs, what):
    end = time.time() + secs
    while time.time() < end:
        v = pred()
        if v:
            return v
        time.sleep(1)
    sys.exit(f"alioth-dump: timed out waiting for {what}")

def check_image(img):
    """Refuse anything but a manifest-backed alioth dump image (P231-LE-3).

    Same gates as tools/alioth-run.sh: Android boot magic, a manifest next to
    the image whose sha256 matches and whose platform is alioth, no QEMU
    variant marker, plus a dump-mode bootarg in the image."""
    try:
        with open(img, "rb") as fh:
            data = fh.read()
    except OSError as exc:
        sys.exit(f"alioth-dump: cannot read image {img}: {exc}")
    if data[:8] != b"ANDROID!":
        sys.exit(f"alioth-dump: refusing image {img}: missing Android boot magic 'ANDROID!'")
    manifest_path = img + ".manifest.json"
    try:
        with open(manifest_path, "r", encoding="utf-8") as fh:
            manifest = json.load(fh)
    except (OSError, json.JSONDecodeError) as exc:
        sys.exit(f"alioth-dump: refusing image {img}: manifest {manifest_path} missing or "
                 f"unreadable ({exc}); build the image with tools/alioth-bootimg.sh")
    actual = hashlib.sha256(data).hexdigest()
    if manifest.get("image_sha256") != actual:
        sys.exit(f"alioth-dump: refusing image {img}: manifest sha256 mismatch; rebuild or re-copy both files")
    if manifest.get("platform") != "alioth":
        sys.exit(f"alioth-dump: refusing image {img}: manifest platform is "
                 f"{manifest.get('platform')!r}, expected 'alioth'")
    if b"BMLLM_VARIANT:qemu-virt" in data:
        sys.exit(f"alioth-dump: refusing image {img}: embedded QEMU variant marker")
    if b"bmllm.ufs=dump-boot_a" not in data and b"bmllm.ufs=dump-boot_b" not in data:
        sys.exit(f"alioth-dump: refusing image {img}: no bmllm.ufs=dump-boot_a|dump-boot_b "
                 "bootarg; this tool only drives dump images")


class Port:
    def __init__(self, path):
        self.fd = os.open(path, os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
        self.buf = b""
    def send(self, s):
        os.write(self.fd, s.encode() + b"\r\n")
    def line(self, timeout):
        end = time.time() + timeout
        while b"\n" not in self.buf:
            left = end - time.time()
            if left <= 0:
                return None
            if select.select([self.fd], [], [], min(left, 1))[0]:
                try:
                    self.buf += os.read(self.fd, 1 << 20)
                except BlockingIOError:
                    pass
        l, _, self.buf = self.buf.partition(b"\n")
        return l.rstrip(b"\r").decode(errors="replace")

def main():
    args = sys.argv[1:]
    explicit = os.environ.get("ANDROID_SERIAL", "")
    if "--serial" in args:
        i = args.index("--serial")
        if i + 1 >= len(args):
            sys.exit("alioth-dump: --serial needs a value")
        explicit = args[i + 1]
        del args[i:i + 2]
    if len(args) != 2:
        sys.exit(__doc__)
    img, out = args
    try:
        serial = device_guard.resolve_serial(explicit, "alioth-dump")
    except device_guard.DeviceError as exc:
        sys.exit(f"error: {exc}")
    check_image(img)
    st = sh("adb", "-s", serial, "get-state").stdout.strip()
    try:
        if st == "device":
            device_guard.verify_android_device(serial, "alioth-dump")
            sh("adb", "-s", serial, "reboot", "bootloader")
        wait(lambda: serial in sh("fastboot", "devices").stdout, 90, "fastboot")
        device_guard.verify_fastboot_product(serial, "alioth-dump")
    except device_guard.DeviceError as exc:
        sys.exit(f"error: {exc}")
    r = sh("fastboot", "-s", serial, "boot", img)
    if r.returncode:
        sys.exit(f"alioth-dump: fastboot boot failed: {r.stderr}")
    path = wait(lambda: (glob.glob("/dev/cu.usbmodem*") or [None])[0], 90, "USB serial")
    time.sleep(1)
    p = Port(path)
    total = None
    t0 = time.time()
    while time.time() - t0 < 120:
        l = p.line(5)
        if l and "dump ready" in l:
            total = int(l.split("len=")[1])
            print("alioth-dump:", l.strip())
            break
        if l and "dump:" in l:
            sys.exit(f"alioth-dump: kernel refused: {l}")
    if total is None:
        sys.exit("alioth-dump: no 'dump ready' from the kernel")
    data = bytearray(total)
    off, retries, t1 = 0, 0, time.time()
    while off < total:
        p.send(f"R {off}")
        got = None
        for _ in range(20):
            l = p.line(10)
            if l is None:
                break
            if l.startswith("B "):
                _, o, n, crc, b64 = l.split(" ", 4)
                if int(o) != off:
                    continue
                chunk = base64.b64decode(b64)
                if len(chunk) == int(n) and binascii.crc32(chunk) == int(crc, 16):
                    got = chunk
                break
            if l.startswith("E "):
                print("alioth-dump: kernel:", l)
                break
        if got is None:
            retries += 1
            if retries > 50:
                sys.exit(f"alioth-dump: too many retries at {off}")
            p.buf = b""
            continue
        data[off:off + len(got)] = got
        off += len(got)
        if off // (8 << 20) != (off - len(got)) // (8 << 20) or off == total:
            rate = off / (time.time() - t1) / 1e6
            print(f"alioth-dump: {off}/{total} bytes, {rate:.2f} MB/s, retries {retries}", flush=True)
    p.send("Q")
    with open(out, "wb") as f:
        f.write(data)
    print(f"alioth-dump: wrote {out} sha256 {hashlib.sha256(data).hexdigest()}")
    end = time.time() + 90
    while time.time() < end:
        l = p.line(5)
        if l and "TUI input backends" in l:
            break
    p.send("reboot")
    print("alioth-dump: sent reboot (phone returns to Android)")

if __name__ == "__main__":
    main()
