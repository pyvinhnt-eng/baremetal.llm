#!/usr/bin/env python3
"""The phone's USB console, which goes on after the cable was out.

    tools/alioth-console.py --log phone.log

Shows what the phone prints and sends the lines you type. When the cable is
pulled or the phone restarts, it waits and goes on; what was printed meanwhile
is fetched (the phone keeps the last 256 KiB). Ctrl-C ends it.
"""
import argparse
import os
import select
import sys
import time

import alioth_link


def note(text):
    print(f"[{text}]", file=sys.stderr, flush=True)


def session(fd, link, emit, typed, end):
    """Until the connection fails (OSError) or `end`."""
    os.write(fd, link.request())
    asked, tries = time.monotonic(), 1
    pending = b""
    while time.monotonic() < end:
        if not link.marked and time.monotonic() - asked > 3:
            if tries == 3:
                raise OSError("no answer to resume")
            os.write(fd, link.request())
            asked, tries = time.monotonic(), tries + 1
        sources = [fd] + ([sys.stdin] if typed else [])
        ready, _, _ = select.select(sources, [fd] if pending else [], [], 0.2)
        if fd in ready:
            data = os.read(fd, 65536)
            if not data:
                raise OSError("disconnected")
            emit(link.feed(data))
        if sys.stdin in ready:
            line = sys.stdin.readline()
            if line:
                pending += line.encode()
            else:
                typed = False
        if pending and link.marked:
            try:
                pending = pending[os.write(fd, pending):]
            except BlockingIOError:
                pass


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--port", default=os.environ.get("ALIOTH_PORT"))
    ap.add_argument("--log", help="also append to this file")
    ap.add_argument("--seconds", type=float, default=float("inf"), help="end after this time")
    ap.add_argument("--quiet", action="store_true", help="only write the log")
    args = ap.parse_args()
    log = open(args.log, "ab") if args.log else None
    link, end = alioth_link.Link(), time.monotonic() + args.seconds
    failed = 0

    def emit(data):
        if log:
            log.write(data)
            log.flush()
        if not args.quiet:
            sys.stdout.buffer.write(data)
            sys.stdout.buffer.flush()

    while time.monotonic() < end:
        try:
            fd = alioth_link.open_port(args.port, min(2.0, max(0.0, end - time.monotonic())))
        except alioth_link.NoPort as error:
            if "several" in str(error):
                raise
            continue
        try:
            session(fd, link, emit, not args.quiet and sys.stdin is not None, end)
        except OSError as error:
            failed = 0 if link.marked else failed + 1
            note(f"{error}; waiting for the phone")
            if failed == 3:
                note("this phone version may not be able to resume")
            time.sleep(0.3)
        finally:
            os.close(fd)
    note(f"{link.at} bytes, {link.lost} lost")


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
    except alioth_link.NoPort as error:
        sys.exit(f"alioth-console: {error}")
