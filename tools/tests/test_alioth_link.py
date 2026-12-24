"""Run: python3 -m unittest discover -s tools/tests"""
import importlib.util
import os
import pathlib
import pty
import random
import sys
import threading
import time
import unittest

TOOLS = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(TOOLS))
import alioth_link  # noqa: E402


def script(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), TOOLS / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class LinkTest(unittest.TestCase):
    def test_pulled_anywhere_the_text_is_whole(self):
        text = b"".join(b"%d\n" % i for i in range(500))
        rng = random.Random(1)
        for _ in range(300):
            link, got, pulls = alioth_link.Link(), b"", 0
            while link.at < len(text):
                _, boot, at = link.request().strip(b"\x1e\n").split()
                start = int(at) if int(boot, 16) == 9 else 0
                # A repeated piece with its mark, as after a repaired transfer.
                again = min(start + 40, len(text))
                wire = b"stale\x1eRESUME 9 %d 0\n" % start + text[start:again + 30]
                wire += b"\x1eRESUME 9 %d 0\n" % again + text[again:]
                wire = wire[: rng.randrange(1, len(wire) + 1)] if pulls < 6 else wire
                pulls += 1
                while wire:
                    n = rng.randrange(1, 200)
                    got += link.feed(wire[:n])
                    wire = wire[n:]
            self.assertEqual((got, link.lost), (text, 0))

    def test_losses_and_a_restart_are_told(self):
        link = alioth_link.Link()
        link.request()
        self.assertEqual(link.feed(b"\x1eRESUME a 0 0\nabc"), b"abc")
        self.assertEqual(link.request(), b"\x1eresume a 3\n")
        self.assertEqual(link.feed(b"\x1eRESUME a 10 7\nxyz"), b"\n[7 bytes lost]\nxyz")
        link.request()
        self.assertEqual(link.feed(b"\x1eRESUME b 0 0\nnew"), b"\n[the phone was restarted]\nnew")
        self.assertEqual((link.at, link.lost), (3, 7))

    def test_only_this_console_is_picked(self):
        def usb(vendor, serial, port):
            return {
                "idVendor": vendor,
                "idProduct": 1,
                "USB Serial Number": serial,
                "IORegistryEntryChildren": [{"IOCalloutDevice": port}],
            }

        ours = usb(0x1209, alioth_link.SERIAL, "/dev/cu.a")
        hub = {"IORegistryEntryChildren": [ours, usb(0x1209, "x", "/dev/cu.b")]}
        self.assertEqual(alioth_link.ports_in([hub, usb(1, "", "/dev/cu.c"), ours]), ["/dev/cu.a"])


class ChatsTest(unittest.TestCase):
    def test_a_load_starts_the_chat_again_after_a_disconnect(self):
        chats = script("alioth-chats")
        master, slave = pty.openpty()
        import tty

        tty.setraw(slave)
        lines = []

        def phone():
            pending = b""
            while True:
                try:
                    pending += os.read(master, 4096)
                except OSError:
                    return
                while b"\n" in pending:
                    line, pending = pending.split(b"\n", 1)
                    lines.append(line.decode())
                    # The cable is out for the second data line.
                    if len(lines) == 3:
                        continue
                    answer = b"serial-input accepted=1 rejected=0"
                    if line.startswith(b"chat begin"):
                        answer = b"CHAT READY"
                    elif line == b"chat end":
                        answer = b"CHAT LOADED 1"
                    os.write(master, b"BMLLM: TUI " + answer + b"\n")

        threading.Thread(target=phone, daemon=True).start()
        device = chats.Phone(os.ttyname(slave), 0.5)
        stderr, sys.stderr = sys.stderr, open(os.devnull, "w")
        try:
            device.run(chats.load_one, bytes(range(150)))
        finally:
            sys.stderr.close()
            sys.stderr = stderr
            device.close()
        starts = [i for i, line in enumerate(lines) if line.startswith("chat begin")]
        self.assertEqual(starts, [0, 3])
        sent = b"".join(bytes.fromhex(l.split()[3]) for l in lines[4:-1])
        self.assertEqual((sent, lines[-1]), (bytes(range(150)), "chat end"))


if __name__ == "__main__":
    unittest.main()
