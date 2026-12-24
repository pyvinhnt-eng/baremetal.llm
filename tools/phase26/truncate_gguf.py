#!/usr/bin/env python3
"""Copy a qwen35 GGUF keeping only its first N trunk layers.

usage: truncate_gguf.py SOURCE.gguf OUT_DIR --layers N [N ...]

Writes OUT_DIR/<source stem>-<N>l.gguf. **The text such a model produces is
meaningless**: it is for comparing token identity and time per layer. N must be
a whole number of recurrent/attention periods. The source is only read; an
existing output is never overwritten. OUT_DIR should be git-ignored (target/).

Changed metadata: block_count, nextn_predict_layers (set to 0),
attention.recurrent_layers (first N) and prism.hadamard.weight_names (names of
dropped tensors removed; the sign tables are per input width and stay).
"""
import argparse
import os
import struct
import sys

SCALARS = {0: "B", 1: "b", 2: "H", 3: "h", 4: "I", 5: "i", 6: "f", 7: "?", 10: "Q", 11: "q", 12: "d"}
# GGML type id -> (elements per block, bytes per block)
TYPES = {0: (1, 4), 1: (1, 2), 2: (32, 18), 8: (32, 34), 10: (256, 84), 11: (256, 110),
         12: (256, 144), 13: (256, 176), 14: (256, 210), 34: (256, 54)}
STRING, ARRAY, UINT32, BOOL = 8, 9, 4, 7
MAX_COUNT = 1 << 24


class Bad(Exception):
    pass


class Reader:
    def __init__(self, f, size):
        self.f, self.size = f, size

    def take(self, n):
        if n < 0 or self.f.tell() + n > self.size:
            raise Bad("truncated header")
        return self.f.read(n)

    def num(self, fmt):
        return struct.unpack("<" + fmt, self.take(struct.calcsize(fmt)))[0]

    def count(self):
        n = self.num("Q")
        if n > MAX_COUNT:
            raise Bad("implausible count")
        return n

    def string(self):
        return self.take(self.count()).decode("utf-8")

    def skip(self, kind, depth=0):
        if kind == STRING:
            self.take(self.count())
        elif kind == ARRAY and depth == 0:
            elem, n = self.num("I"), self.count()
            for _ in range(n):
                self.skip(elem, 1)
        elif kind in SCALARS:
            self.take(struct.calcsize(SCALARS[kind]))
        else:
            raise Bad(f"unknown value type {kind}")


def pack_string(s):
    b = s.encode("utf-8")
    return struct.pack("<Q", len(b)) + b


def read_header(f, size):
    """(version, [(key, type, raw value)], [(name, dims, type, offset, bytes)], data start, alignment)."""
    r = Reader(f, size)
    if r.take(4) != b"GGUF":
        raise Bad("not a GGUF file")
    version = r.num("I")
    if version not in (2, 3):
        raise Bad(f"unsupported GGUF version {version}")
    n_tensors, n_kv = r.count(), r.count()
    kv, seen = [], set()
    for _ in range(n_kv):
        key, kind = r.string(), r.num("I")
        start = f.tell()
        r.skip(kind)
        end = f.tell()
        f.seek(start)
        kv.append((key, kind, r.take(end - start)))
        if key in seen:
            raise Bad(f"duplicate key {key}")
        seen.add(key)
    align = 32
    for key, kind, raw in kv:
        if key == "general.alignment":
            if kind != UINT32:
                raise Bad("general.alignment is not u32")
            align = struct.unpack("<I", raw)[0]
    if align == 0 or align & (align - 1):
        raise Bad("bad alignment")
    tensors, names = [], set()
    for _ in range(n_tensors):
        name = r.string()
        n_dims = r.num("I")
        if not 1 <= n_dims <= 4:
            raise Bad(f"{name}: bad dimension count")
        dims = [r.num("Q") for _ in range(n_dims)]
        kind, offset = r.num("I"), r.num("Q")
        if kind not in TYPES:
            raise Bad(f"{name}: unsupported tensor type {kind}")
        elements = 1
        for d in dims:
            elements *= d
        per, block = TYPES[kind]
        if elements == 0 or dims[0] % per:
            raise Bad(f"{name}: shape does not fit its type")
        if name in names:
            raise Bad(f"duplicate tensor {name}")
        names.add(name)
        tensors.append((name, dims, kind, offset, elements // per * block))
    data = (f.tell() + align - 1) // align * align
    for name, _, _, offset, length in tensors:
        if offset % align or data + offset + length > size:
            raise Bad(f"{name}: data outside the file")
    return version, kv, tensors, data, align


def value(kv, key, kind):
    for k, t, raw in kv:
        if k == key:
            if t != kind:
                raise Bad(f"{key}: unexpected type")
            return raw
    raise Bad(f"missing {key}")


def layer_of(name):
    """The layer of blk.N.*, or None."""
    parts = name.split(".")
    if parts[0] != "blk":
        return None
    if len(parts) < 3 or not parts[1].isdigit():
        raise Bad(f"bad tensor name {name}")
    return int(parts[1])


def plan(kv, tensors, keep):
    """The new metadata and tensor list for `keep` layers."""
    if value(kv, "general.architecture", STRING)[8:] != b"qwen35":
        raise Bad("only qwen35 is supported")
    total = struct.unpack("<I", value(kv, "qwen35.block_count", UINT32))[0]
    nextn = 0
    if any(k == "qwen35.nextn_predict_layers" for k, _, _ in kv):
        nextn = struct.unpack("<I", value(kv, "qwen35.nextn_predict_layers", UINT32))[0]
    trunk = total - nextn
    raw = value(kv, "qwen35.attention.recurrent_layers", ARRAY)
    elem, n = struct.unpack_from("<IQ", raw)
    if elem != BOOL or n != total or len(raw) != 12 + n:
        raise Bad("recurrent_layers does not match block_count")
    recurrent = [b != 0 for b in raw[12:12 + trunk]]
    if all(recurrent):
        raise Bad("no attention layer")
    period = recurrent.index(False) + 1
    pattern = recurrent[:period]
    if any(recurrent[i] != pattern[i % period] for i in range(trunk)):
        raise Bad("the layer pattern is not periodic")
    if not 0 < keep <= trunk or keep % period:
        raise Bad(f"--layers must be a multiple of {period} up to {trunk}, not {keep}")

    kept = [t for t in tensors if (layer := layer_of(t[0])) is None or layer < keep]
    for i in range(keep):
        if not any(layer_of(t[0]) == i for t in kept):
            raise Bad(f"layer {i} has no tensor")
    names = {t[0] for t in kept}

    out = []
    for key, kind, raw in kv:
        if key == "qwen35.block_count":
            raw = struct.pack("<I", keep)
        elif key == "qwen35.nextn_predict_layers":
            raw = struct.pack("<I", 0)
        elif key == "qwen35.attention.recurrent_layers":
            raw = struct.pack("<IQ", BOOL, keep) + bytes(recurrent[:keep])
        elif key == "prism.hadamard.weight_names":
            if kind != ARRAY or struct.unpack_from("<I", raw)[0] != STRING:
                raise Bad("weight_names is not a string array")
            count = struct.unpack_from("<Q", raw, 4)[0]
            at, rotated = 12, []
            for _ in range(count):
                length = struct.unpack_from("<Q", raw, at)[0]
                name = raw[at + 8:at + 8 + length].decode("utf-8")
                at += 8 + length
                if name in names:
                    rotated.append(name)
                elif layer_of(name) is None or layer_of(name) < keep:
                    raise Bad(f"rotated tensor {name} is missing")
            raw = struct.pack("<IQ", STRING, len(rotated)) + b"".join(map(pack_string, rotated))
        out.append((key, kind, raw))
    return out, kept


def write(source, data_start, version, kv, tensors, align, path):
    head = bytearray(b"GGUF" + struct.pack("<IQQ", version, len(tensors), len(kv)))
    for key, kind, raw in kv:
        head += pack_string(key) + struct.pack("<I", kind) + raw
    offset = 0
    for name, dims, kind, _, length in tensors:
        head += pack_string(name) + struct.pack("<I", len(dims))
        head += struct.pack(f"<{len(dims)}QIQ", *dims, kind, offset)
        offset = (offset + length + align - 1) // align * align
    head += bytes(-len(head) % align)
    partial = path + ".partial"
    # "x": never write over anything, the source included.
    with open(partial, "xb") as out:
        try:
            out.write(head)
            for name, _, _, at, length in tensors:
                source.seek(data_start + at)
                left = length
                while left:
                    chunk = source.read(min(left, 1 << 22))
                    if not chunk:
                        raise Bad(f"{name}: source ended early")
                    out.write(chunk)
                    left -= len(chunk)
                out.write(bytes(-length % align))
        except BaseException:
            os.unlink(partial)
            raise
    os.link(partial, path)  # fails if `path` exists
    os.unlink(partial)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("source")
    p.add_argument("out_dir")
    p.add_argument("--layers", type=int, nargs="+", required=True)
    a = p.parse_args()
    stem = os.path.splitext(os.path.basename(a.source))[0]
    try:
        with open(a.source, "rb") as f:
            size = os.fstat(f.fileno()).st_size
            version, kv, tensors, data_start, align = read_header(f, size)
            os.makedirs(a.out_dir, exist_ok=True)
            for keep in a.layers:
                new_kv, kept = plan(kv, tensors, keep)
                path = os.path.join(a.out_dir, f"{stem}-{keep}l.gguf")
                if os.path.exists(path):
                    raise Bad(f"{path} already exists")
                write(f, data_start, version, new_kv, kept, align, path)
                ternary = sum(t[4] for t in kept if t[2] == 34)
                print(f"{path}: {keep} layers, {os.path.getsize(path)} bytes, "
                      f"{ternary * 56 // 54} bytes of TQ1_0 GPU weights. MEANINGLESS TEXT: "
                      "for token identity and time per layer only.")
    except (Bad, OSError, UnicodeError, struct.error) as e:
        sys.exit(f"truncate_gguf: {e}")


if __name__ == "__main__":
    main()
