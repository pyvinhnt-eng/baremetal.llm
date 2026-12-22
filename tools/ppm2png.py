#!/usr/bin/env python3
"""Convert binary PPM (P6, maxval 255) files to PNG using only the stdlib.

Usage: tools/ppm2png.py IN.ppm [IN2.ppm ...] [--out-dir DIR]
Each output is written next to its input (or into DIR) with a .png suffix.
Pixel data is copied unchanged: this is a lossless container conversion of
real renderer output, never an edit.
"""
import os
import struct
import sys
import zlib


def read_ppm(path):
    with open(path, "rb") as f:
        data = f.read()
    fields, pos = [], 0
    while len(fields) < 4:
        while data[pos:pos + 1].isspace():
            pos += 1
        if data[pos:pos + 1] == b"#":
            while data[pos:pos + 1] not in (b"\n", b""):
                pos += 1
            continue
        start = pos
        while not data[pos:pos + 1].isspace():
            pos += 1
        fields.append(data[start:pos])
    if fields[0] != b"P6" or int(fields[3]) != 255:
        raise ValueError(f"{path}: only P6 maxval 255 is supported")
    w, h = int(fields[1]), int(fields[2])
    pixels = data[pos + 1:pos + 1 + w * h * 3]
    if len(pixels) != w * h * 3:
        raise ValueError(f"{path}: truncated pixel data")
    return w, h, pixels


def write_png(path, w, h, rgb):
    def chunk(tag, body):
        c = struct.pack(">I", len(body)) + tag + body
        return c + struct.pack(">I", zlib.crc32(tag + body) & 0xFFFFFFFF)

    stride = w * 3
    raw = b"".join(b"\x00" + rgb[y * stride:(y + 1) * stride] for y in range(h))
    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 9))
    png += chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


def main(argv):
    out_dir = None
    if "--out-dir" in argv:
        i = argv.index("--out-dir")
        out_dir = argv[i + 1]
        argv = argv[:i] + argv[i + 2:]
        os.makedirs(out_dir, exist_ok=True)
    if not argv:
        print(__doc__, file=sys.stderr)
        return 2
    for src in argv:
        w, h, rgb = read_ppm(src)
        name = os.path.splitext(os.path.basename(src))[0] + ".png"
        dst = os.path.join(out_dir or os.path.dirname(src) or ".", name)
        write_png(dst, w, h, rgb)
        print(f"{dst} {w}x{h}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
