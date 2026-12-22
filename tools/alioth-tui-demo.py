#!/usr/bin/env python3
"""Replay the standalone TUI demo against an already booted alioth USB console."""

import argparse
import os
import re
import select
import termios
import time
import tty


PREFIX = "BMLLM: TUI "


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


class Console:
    def __init__(self, fd, timeout):
        self.fd = fd
        self.timeout = timeout
        self.pending = b""

    def send(self, *commands):
        data = ("\n".join(commands) + "\n").encode("ascii")
        deadline = time.monotonic() + self.timeout
        while data:
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not select.select([], [self.fd], [], remaining)[1]:
                raise RuntimeError("serial write timed out")
            try:
                data = data[os.write(self.fd, data):]
            except BlockingIOError:
                continue

    def line(self, deadline):
        while b"\n" not in self.pending:
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not select.select([self.fd], [], [], remaining)[0]:
                raise RuntimeError("serial read timed out")
            try:
                data = os.read(self.fd, 4096)
            except BlockingIOError:
                continue
            require(data, "serial console disconnected")
            self.pending += data
        line, self.pending = self.pending.split(b"\n", 1)
        line = line.decode("utf-8", "replace").rstrip("\r")
        print(line, flush=True)
        require(
            not line.startswith(PREFIX + "serial-input REJECT")
            and not line.startswith(PREFIX + "thermal refused")
            and not line.startswith(PREFIX + "thermal generation stopped"),
            line,
        )
        return line

    def wait(self, prefix):
        deadline = time.monotonic() + self.timeout
        try:
            while True:
                line = self.line(deadline)
                if line.startswith(PREFIX + prefix):
                    return line
        except RuntimeError as exc:
            raise RuntimeError(f"waiting for {prefix!r}: {exc}") from exc

    def snapshot(self, screen):
        self.send("status")
        status = self.wait("STATUS screen=")
        require(f"screen={screen} " in status, f"expected {screen}, got {status}")
        require("width=1080 height=2400 " in status, f"unexpected geometry: {status}")
        hits, keys, view = {}, {}, None
        deadline = time.monotonic() + self.timeout
        while (line := self.line(deadline)) != PREFIX + "STATUS END":
            if line.startswith((PREFIX + "HIT ", PREFIX + "KEYCAP ")):
                _, _, kind, name, *rect = line.split()
                (hits if kind == "HIT" else keys)[name] = tuple(map(int, rect))
            elif line.startswith(PREFIX + "VIEW "):
                view = tuple(map(int, line.split()[3:]))
        return hits, keys, view

    def tap(self, rect):
        x, y, w, h = rect
        self.send(f"tap {x + w // 2} {y + h // 2}")

    def turn(self, *, cancel=False):
        self.wait("tokens=1 ")
        if cancel:
            self.send("cancel")
            self.wait("CHAT interrupted by input")
        idle = self.wait("CHAT state=idle ")
        return int(re.search(r"\bctx=(\d+)", idle)[1])


def step(number, description):
    print(f"\n[{number}/9] {description}", flush=True)


def demo(console, reboot):
    step(1, "Check portrait System overview and model")
    hits, _, _ = console.snapshot("system")

    step(2, "Open Chat and edit a prompt with the on-screen keyboard and serial keys")
    console.tap(hits["nav_chat"])
    hits, keys, _ = console.snapshot("chat")
    console.tap(keys["h"])
    console.send("key elx", "backspace", "key lo")
    hits, _, view = console.snapshot("chat")
    require(view[4] == 5, "expected five prompt characters")

    step(3, "Send and stream the first reply")
    console.tap(hits["chat_send"])
    first_ctx = console.turn()

    step(4, "Send a follow-up in the same conversation")
    console.send("key What did I just say?", "enter")
    require(console.turn() > first_ctx, "second turn did not grow context")

    step(5, "Cancel a reply after its first token")
    console.send("key Tell me a long story about a dragon.", "enter")
    console.turn(cancel=True)

    step(6, "Fill visible history with /help and swipe back")
    for _ in range(6):
        console.send("key /help", "enter")
        hits, _, view = console.snapshot("chat")
        if view[5] > 0:
            break
    require(view[5] > 0, "transcript did not reach scrollback")
    x, y, w, h = view[:4]
    console.send(f"swipe {x + w // 2} {y + h // 4} {x + w // 2} {y + 3 * h // 4}")
    _, _, view = console.snapshot("chat")
    require(view[6] > 0, "swipe did not move the transcript")

    step(7, "Run benchmark with one warm-up and one measured repetition")
    console.tap(hits["nav_benchmark"])
    hits, _, _ = console.snapshot("benchmark")
    for _ in range(2):
        console.tap(hits["bench_adjust_6_-1"])
        hits, _, _ = console.snapshot("benchmark")
    console.tap(hits["bench_run"])
    console.wait("BENCH running")
    console.wait("BENCH finished")
    hits, _, _ = console.snapshot("benchmark")
    console.tap(hits["bench_view"])
    hits, _, _ = console.snapshot("benchmark")

    step(8, "Open System diagnostics and change a setting")
    console.tap(hits["nav_system"])
    hits, _, _ = console.snapshot("system")
    console.tap(hits["system_diagnostics"])
    hits, _, _ = console.snapshot("system")
    console.tap(hits["nav_config"])
    hits, _, _ = console.snapshot("config")
    console.tap(hits["config_adjust_0_1"])
    require("error=false" in console.wait("CONFIG "), "setting was rejected")
    hits, _, _ = console.snapshot("config")

    step(9, "Confirm Reboot from Config")
    require("reboot" in hits, "Config has no reboot control")
    if reboot:
        console.tap(hits["reboot"])
        time.sleep(0.2)
        console.tap(hits["reboot"])
        console.wait("system request: reboot")
    else:
        print("Reboot skipped. Pass --reboot to execute the two taps.", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", required=True, help="USB serial TTY, e.g. /dev/cu.usbmodem1101")
    parser.add_argument("--timeout", type=float, default=150, help="seconds to wait per milestone")
    parser.add_argument("--reboot", action="store_true", help="confirm the final reboot to Android")
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error("--timeout must be positive")
    try:
        fd = os.open(args.port, os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
        try:
            tty.setraw(fd)
            mode = termios.tcgetattr(fd)
            mode[2] |= termios.CLOCAL
            termios.tcsetattr(fd, termios.TCSANOW, mode)
            demo(Console(fd, args.timeout), args.reboot)
        finally:
            os.close(fd)
    except (OSError, RuntimeError, KeyError, TypeError) as exc:
        parser.exit(1, f"Alioth TUI demo stopped: {exc}\n")


if __name__ == "__main__":
    main()
