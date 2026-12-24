#!/usr/bin/env python3
"""Write a machine-readable manifest of a GGUF header. Usage: manifest.py MODEL.gguf > manifest.json

Large arrays (vocabulary, merges, signs) are stored as length plus SHA-256.
"""
import hashlib
import json
import struct
import sys

SCALARS = {0: "B", 1: "b", 2: "H", 3: "h", 4: "I", 5: "i", 6: "f", 7: "?", 10: "Q", 11: "q", 12: "d"}
# GGML type id -> (name, elements per block, bytes per block)
TYPES = {0: ("F32", 1, 4), 1: ("F16", 1, 2), 2: ("Q4_0", 32, 18), 8: ("Q8_0", 32, 34), 10: ("Q2_K", 256, 84),
         11: ("Q3_K", 256, 110), 12: ("Q4_K", 256, 144), 13: ("Q5_K", 256, 176), 14: ("Q6_K", 256, 210),
         34: ("TQ1_0", 256, 54)}


def main():
    with open(sys.argv[1], "rb") as f:
        def rd(fmt):
            return struct.unpack("<" + fmt, f.read(struct.calcsize(fmt)))[0]

        def string():
            return f.read(rd("Q")).decode("utf-8", "replace")

        def value(t):
            if t == 8:
                return string()
            if t == 9:
                elem, n = rd("I"), rd("Q")
                return [value(elem) for _ in range(n)]
            return rd(SCALARS[t])

        if f.read(4) != b"GGUF":
            sys.exit("not a GGUF file")
        version, n_tensors, n_kv = rd("I"), rd("Q"), rd("Q")
        meta = {}
        for _ in range(n_kv):
            key = string()
            v = value(rd("I"))
            if isinstance(v, list) and len(v) > 500:
                v = {"len": len(v), "sha256": hashlib.sha256(json.dumps(v).encode()).hexdigest()}
            meta[key] = v
        tensors = []
        for _ in range(n_tensors):
            name = string()
            dims = [rd("Q") for _ in range(rd("I"))]
            tid, offset = rd("I"), rd("Q")
            tname, elems, size = TYPES.get(tid, (f"unknown-{tid}", 0, 0))
            count = 1
            for d in dims:
                count *= d
            tensors.append({"name": name, "dims": dims, "type_id": tid, "type": tname, "offset": offset,
                            "bytes": count // elems * size if elems else None})
        align = meta.get("general.alignment", 32)
        data = (f.tell() + align - 1) // align * align
    json.dump({"gguf_version": version, "data_offset": data, "metadata": meta, "tensors": tensors}, sys.stdout, indent=1)
    print()


if __name__ == "__main__":
    main()
