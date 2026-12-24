#!/usr/bin/env python3
"""Save the phone's chats to a file on this computer, and load them again.

The phone keeps its chats in memory only, so they are gone after a restart:
    tools/alioth-chats.py save my-chats.bmc
    ... restart the phone into the touch interface ...
    tools/alioth-chats.py load my-chats.bmc

The file holds the text of your chats, unencrypted, readable only by you. An
existing file is never replaced. Loading adds chats and replaces none; one that
is already on the phone is not added twice. Stop a running reply first. When the
cable is pulled, it waits for the phone and starts the current chat again.
"""
import argparse
import binascii
import os
import select
import struct
import sys
import time

import alioth_link

PREFIX = "BMLLM: TUI "
HEADER = 12  # magic, kind, version, payload length (docs/phase17/persistence.md)
MAX_RECORD = 256 * 1024
LINE_BYTES = 64


class Failed(Exception):
    pass


class Lost(Failed):
    """The connection failed: worth another try."""


def check(record):
    """The record's length and checksum, as crates/persist writes them."""
    if len(record) < HEADER + 4 or record[:4] != b"BMLP":
        raise Failed("not a chat")
    length = struct.unpack_from("<I", record, 8)[0]
    if len(record) != HEADER + length + 4:
        raise Failed("a chat has the wrong length")
    if struct.unpack("<I", record[-4:])[0] != binascii.crc32(record[:-4]):
        raise Failed("a chat is damaged")


def split(data):
    """The chats in a saved file."""
    chats = []
    while data:
        if len(data) < HEADER:
            raise Failed("the file ends inside a chat")
        end = HEADER + struct.unpack_from("<I", data, 8)[0] + 4
        check(data[:end])
        chats.append(data[:end])
        data = data[end:]
    return chats


class Console:
    def __init__(self, fd, timeout):
        self.fd, self.timeout, self.pending = fd, timeout, b""

    def send(self, line):
        data = line.encode("ascii") + b"\n"
        end = time.monotonic() + self.timeout
        while data:
            left = end - time.monotonic()
            if left <= 0 or not select.select([], [self.fd], [], left)[1]:
                raise Lost("the phone does not take any input")
            try:
                data = data[os.write(self.fd, data):]
            except BlockingIOError:
                pass

    def line(self):
        """The next line of the touch interface, without its prefix."""
        end = time.monotonic() + self.timeout
        while True:
            while b"\n" in self.pending:
                line, self.pending = self.pending.split(b"\n", 1)
                line = line.decode("utf-8", "replace").rstrip("\r")
                if PREFIX in line:
                    return line.split(PREFIX, 1)[1]
            left = end - time.monotonic()
            if left <= 0 or not select.select([self.fd], [], [], left)[0]:
                raise Lost("no answer: is the touch interface running?")
            try:
                data = os.read(self.fd, 65536)
            except BlockingIOError:
                continue
            if not data:
                raise Lost("the phone was disconnected")
            self.pending += data

    def wait(self, *starts):
        while True:
            line = self.line()
            if line.startswith("CHAT ERROR"):
                raise Failed("the phone says:" + line[len("CHAT ERROR"):])
            if line.startswith("serial-input REJECT"):
                raise Failed("the phone did not understand: " + line)
            if line.startswith(starts):
                return line


def save(console):
    console.send("chats save")
    count = int(console.wait("CHATS BEGIN ").split()[2])
    chats, lengths = [], []
    while True:
        line = console.wait("CHAT ", "DATA ", "CHATS END")
        words = line.split()
        if line.startswith("CHATS END"):
            break
        if words[0] == "CHAT":
            if int(words[1]) != len(chats):
                raise Lost("a chat went missing on the way")
            chats.append(b"")
            lengths.append(int(words[2]))
        else:
            index, offset = int(words[1]), int(words[2])
            if index != len(chats) - 1 or offset != len(chats[-1]):
                raise Lost("a line went missing on the way")
            chats[-1] += bytes.fromhex(words[3])
    if len(chats) != count or [len(c) for c in chats] != lengths:
        raise Lost("not everything arrived")
    for chat in chats:
        check(chat)
    return chats


def load_one(console, chat):
    console.send(f"chat begin {len(chat)}")
    console.wait("CHAT READY")
    for offset in range(0, len(chat), LINE_BYTES):
        console.send(f"chat data {offset} {chat[offset:offset + LINE_BYTES].hex()}")
        # One line at a time: the phone reads a few hundred bytes a turn.
        console.wait("serial-input accepted=")
    console.send("chat end")
    console.wait("CHAT LOADED ")


class Phone:
    """Runs a step on the console, again after a lost connection."""

    TRIES = 5

    def __init__(self, port, timeout, wait=60.0):
        self.port, self.timeout, self.wait = port, timeout, wait
        self.fd = None

    def close(self):
        if self.fd is not None:
            os.close(self.fd)
            self.fd = None

    def run(self, step, *args):
        for left in reversed(range(self.TRIES)):
            try:
                if self.fd is None:
                    self.fd = alioth_link.open_port(self.port, self.wait)
                return step(Console(self.fd, self.timeout), *args)
            except (Lost, OSError) as error:
                self.close()
                if not left:
                    raise
                print(f"{error}; trying again", file=sys.stderr)
                time.sleep(0.5)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("action", choices=["save", "load"])
    ap.add_argument("file")
    ap.add_argument("--port", default=os.environ.get("ALIOTH_PORT"))
    ap.add_argument("--timeout", type=float, default=20.0)
    args = ap.parse_args()
    if args.action == "load":
        with open(args.file, "rb") as f:
            chats = split(f.read())
        if any(len(chat) > MAX_RECORD for chat in chats):
            raise Failed("a chat is too large")
    elif os.path.exists(args.file):
        raise Failed(f"{args.file} exists already")
    phone = Phone(args.port, args.timeout)
    try:
        if args.action == "load":
            for number, chat in enumerate(chats, 1):
                phone.run(load_one, chat)
                print(f"loaded {number} of {len(chats)}")
            return
        chats = phone.run(save)
    finally:
        phone.close()
    with os.fdopen(os.open(args.file, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as f:
        f.write(b"".join(chats))
    print(f"saved {len(chats)} chats to {args.file}")


if __name__ == "__main__":
    try:
        main()
    except (Failed, alioth_link.NoPort, OSError, ValueError) as error:
        sys.exit(f"alioth-chats: {error}")
