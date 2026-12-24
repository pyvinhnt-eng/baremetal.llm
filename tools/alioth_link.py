"""Finds the phone's USB console and goes on where it was after a disconnect.

The device's half, and the lines on the wire, are in crates/usb-acm/src/link.rs.
"""
import glob
import os
import plistlib
import subprocess
import sys
import termios
import time
import tty

VENDOR, PRODUCT, SERIAL = 0x1209, 0x0001, "alioth-acm-0001"
MARK = 0x1E


class NoPort(Exception):
    pass


def ports_in(registry):
    """The console ports of our device in the output of `ioreg -a`."""
    found = set()

    def callouts(node):
        if "IOCalloutDevice" in node:
            found.add(node["IOCalloutDevice"])
        for child in node.get("IORegistryEntryChildren", []):
            callouts(child)

    def walk(node):
        if (node.get("idVendor"), node.get("idProduct")) == (VENDOR, PRODUCT) and node.get(
            "USB Serial Number"
        ) == SERIAL:
            callouts(node)
        for child in node.get("IORegistryEntryChildren", []):
            walk(child)

    for node in registry:
        walk(node)
    return sorted(found)


def find_ports():
    if sys.platform != "darwin":
        return sorted(glob.glob(f"/dev/serial/by-id/*{SERIAL}*"))
    # It fails when there is no USB device at all, as with the cable out.
    out = subprocess.run(
        ["ioreg", "-a", "-r", "-c", "IOUSBHostDevice", "-l"], capture_output=True
    ).stdout
    return ports_in(plistlib.loads(out)) if out.strip() else []


def open_port(name=None, wait=0.0):
    """Opens the phone's console, waiting up to `wait` seconds for it."""
    end = time.monotonic() + wait
    while True:
        ports = [name] if name else find_ports()
        if len(ports) > 1:
            raise NoPort("several phones with this console found; pass --port")
        if ports and os.path.exists(ports[0]):
            try:
                # O_NONBLOCK: a blocking open can wait for carrier on macOS.
                fd = os.open(ports[0], os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
                tty.setraw(fd)
                mode = termios.tcgetattr(fd)
                mode[2] |= termios.CLOCAL
                termios.tcsetattr(fd, termios.TCSANOW, mode)
                return fd
            except (OSError, termios.error):
                pass  # still appearing
        if time.monotonic() >= end:
            raise NoPort("the phone's USB console was not found")
        time.sleep(0.2)


class Link:
    """Puts the received bytes together to one text without gaps or repeats."""

    def __init__(self):
        self.boot = 0
        self.at = 0  # position after the last text received
        self.lost = 0
        self.skip = 0
        self.line = None
        self.marked = False  # the device told a position on this connection
        self.notes = []

    def request(self):
        """What to send after connecting."""
        self.line, self.skip, self.marked = None, 0, False
        return f"\x1eresume {self.boot:x} {self.at}\n".encode()

    def feed(self, data):
        """The new text in `data`. Everything before the first mark of a
        connection is dropped: it comes again."""
        out = bytearray()
        i = 0
        while i < len(data):
            if self.line is None:
                end = data.find(MARK, i)
                end = len(data) if end < 0 else end
                if self.marked:
                    text = data[i:end]
                    drop = min(self.skip, len(text))
                    self.skip -= drop
                    out += text[drop:]
                    self.at += len(text) - drop
                if end < len(data):
                    self.line = b""
                i = end + 1
            else:
                end = data.find(b"\n", i)
                self.line += data[i:] if end < 0 else data[i:end]
                if end < 0:
                    break
                out += self._mark(self.line)
                self.line = None
                i = end + 1
        return bytes(out)

    def _mark(self, line):
        words = line.split(b" ")
        if len(words) != 4 or words[0] != b"RESUME":
            return b""
        boot, position = int(words[1], 16), int(words[2])
        note = b""
        if self.boot and boot != self.boot:
            note = b"\n[the phone was restarted]\n"
            self.at = 0
        gap = position - self.at
        if gap > 0:
            self.lost += gap
            note += b"\n[%d bytes lost]\n" % gap
        self.boot, self.skip, self.marked = boot, max(-gap, 0), True
        self.at = max(self.at, position)
        return note
