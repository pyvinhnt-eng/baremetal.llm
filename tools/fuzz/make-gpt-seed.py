#!/usr/bin/env python3
"""Write a small valid GPT disk image (512-byte blocks) for fuzz seeding.

Usage: make-gpt-seed.py OUT [--blocks N]

Layout facts from the UEFI specification: protective MBR in LBA 0, primary
header at LBA 1, 128 entries of 128 bytes from LBA 2, backup entries and
header at the end of the disk. Two partitions named "boot" and "models".
"""
import struct
import sys
import uuid
import zlib

BS = 512
ENTRIES = 128
ENTRY_SIZE = 128
ARRAY_BLOCKS = ENTRIES * ENTRY_SIZE // BS  # 32


def header(cur, backup, first, last, disk_guid, entries_lba, array_crc):
    h = struct.pack(
        "<8sIIIIQQQQ16sQIII",
        b"EFI PART", 0x00010000, 92, 0, 0,
        cur, backup, first, last, disk_guid,
        entries_lba, ENTRIES, ENTRY_SIZE, array_crc,
    )
    crc = zlib.crc32(h) & 0xFFFFFFFF
    h = h[:16] + struct.pack("<I", crc) + h[20:]
    return h + b"\0" * (BS - len(h))


def entry(type_guid, part_guid, first, last, name):
    n = name.encode("utf-16-le")[:72]
    return struct.pack("<16s16sQQQ72s", type_guid, part_guid, first, last, 0, n)


def main():
    out = sys.argv[1]
    blocks = 2048
    if "--blocks" in sys.argv:
        blocks = int(sys.argv[sys.argv.index("--blocks") + 1])
    # Fixed GUIDs keep the seed deterministic.
    basic = uuid.UUID("EBD0A0A2-B9E5-4433-87C0-68B6B72699C7").bytes_le
    disk = uuid.UUID("00000000-0000-4000-8000-000000000001").bytes_le
    p1 = uuid.UUID("00000000-0000-4000-8000-000000000002").bytes_le
    p2 = uuid.UUID("00000000-0000-4000-8000-000000000003").bytes_le
    first_usable = 2 + ARRAY_BLOCKS
    last_usable = blocks - 2 - ARRAY_BLOCKS
    mid = first_usable + (last_usable - first_usable) // 2
    arr = entry(basic, p1, first_usable, mid - 1, "boot")
    arr += entry(basic, p2, mid, last_usable, "models")
    arr += b"\0" * (ENTRIES * ENTRY_SIZE - len(arr))
    acrc = zlib.crc32(arr) & 0xFFFFFFFF

    img = bytearray(blocks * BS)
    # Protective MBR: one 0xEE partition covering the disk.
    pe = struct.pack("<B3sB3sII", 0, b"\0\x02\0", 0xEE, b"\xff\xff\xff", 1,
                     min(blocks - 1, 0xFFFFFFFF))
    img[446:462] = pe
    img[510:512] = b"\x55\xaa"
    img[BS:2 * BS] = header(1, blocks - 1, first_usable, last_usable, disk, 2, acrc)
    img[2 * BS:2 * BS + len(arr)] = arr
    bk_arr = blocks - 1 - ARRAY_BLOCKS
    img[bk_arr * BS:bk_arr * BS + len(arr)] = arr
    img[(blocks - 1) * BS:] = header(blocks - 1, 1, first_usable, last_usable,
                                      disk, bk_arr, acrc)
    with open(out, "wb") as f:
        f.write(img)


if __name__ == "__main__":
    main()
