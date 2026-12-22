#!/usr/bin/env python3
"""Chat with a bare-metal kernel in `bmllm.mode=chat` over USB serial.

Interactive (type, Enter sends; Ctrl-] quits, the phone keeps running):
    tools/alioth-chat.py
Scripted (each message waits for the reply; transcript to stdout/--log):
    tools/alioth-chat.py --say "Hello!" --say "Tell me a joke." [--log F]

Boot the phone first, e.g. tools/alioth-run.sh target/alioth/chat.img --hold.
Type `reboot` to send the phone back to Android.
"""
import argparse
import glob
import os
import select
import sys
import termios
import time
import tty

ap = argparse.ArgumentParser()
ap.add_argument("--port", default=None)
ap.add_argument("--say", action="append", default=[])
ap.add_argument("--log", default=None)
ap.add_argument("--timeout", type=float, default=120.0)
args = ap.parse_args()

port = args.port or os.environ.get("ALIOTH_PORT")
if not port:
    # Never guess between several USB modems (P231-LE-4): pick only when one
    # is attached, otherwise ask for --port / ALIOTH_PORT.
    ports = sorted(glob.glob("/dev/tty.usbmodem*"))
    if not ports:
        sys.exit("no /dev/tty.usbmodem* port: is the phone running a bmllm.usb=acm image?")
    if len(ports) > 1:
        sys.exit("several USB serial ports (" + ", ".join(ports) + "); pass --port or set ALIOTH_PORT")
    port = ports[0]
# O_NONBLOCK open: a blocking open of /dev/tty.* waits for carrier on macOS.
fd = os.open(port, os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
tty.setraw(fd)
a = termios.tcgetattr(fd)
a[2] |= termios.CLOCAL
termios.tcsetattr(fd, termios.TCSANOW, a)
log = open(args.log, "ab") if args.log else None


def emit(data):
    sys.stdout.buffer.write(data)
    sys.stdout.buffer.flush()
    if log:
        log.write(data)


def read_until(marker, timeout):
    buf, end = b"", time.time() + timeout
    while time.time() < end:
        r, _, _ = select.select([fd], [], [], 0.2)
        if r:
            try:
                d = os.read(fd, 4096)
            except BlockingIOError:
                continue
            emit(d)
            buf += d
            if marker in buf:
                return True
    return False


def send(text):
    for ch in text.encode():
        while True:
            try:
                os.write(fd, bytes([ch]))
                break
            except BlockingIOError:
                time.sleep(0.002)


if args.say:
    send("\r")  # re-show the prompt
    read_until(b"you> ", 5)
    for msg in args.say:
        send(msg + "\r")
        if not read_until(b"you> ", args.timeout):
            sys.exit("\n[no reply within %.0f s]" % args.timeout)
    print()
    sys.exit(0)

print("[connected to %s; Ctrl-] quits, 'reboot' returns the phone to Android]" % port)
old = termios.tcgetattr(sys.stdin)
tty.setraw(sys.stdin.fileno())
try:
    send("\r")
    while True:
        r, _, _ = select.select([fd, sys.stdin], [], [])
        if fd in r:
            try:
                d = os.read(fd, 4096)
            except BlockingIOError:
                d = b""
            except OSError:
                break
            emit(d.replace(b"\n", b"\r\n").replace(b"\r\r\n", b"\r\n"))
        if sys.stdin in r:
            c = os.read(sys.stdin.fileno(), 64)
            if b"\x1d" in c:
                break
            send(c.decode("utf-8", "ignore"))
finally:
    termios.tcsetattr(sys.stdin, termios.TCSADRAIN, old)
    print("\r\n[disconnected]")
