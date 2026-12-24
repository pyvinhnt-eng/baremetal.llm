#!/usr/bin/env python3
"""Give the Qwen3.5-0.8B F16 GGUF the same bytes on every computer.

convert_hf_to_gguf.py stores `ssm_a` as `-exp(A_log)`. The last bit of `exp`
depends on the processor and the maths library, so an x86-64 conversion
differs from the pinned file in a few of these 288 numbers, by one step
(about 1e-7 of the value), and its SHA-256 can never match. This sets each
number to the pinned file's one. A number that is not within MAX_STEPS of a
pinned one is an error, not a rounding difference: nothing is written then.
fetch.sh checks the whole file's SHA-256 afterwards, as before.

usage: pin-ssm-a.py GGUF_PY_DIR FILE.gguf
"""
import sys

MAX_STEPS = 4
TENSORS, NUMBERS = 18, 288

# Every different `ssm_a` number of the pinned file, as IEEE 754 single bits.
PINNED = """
    bab36c8f bd2bb976 bd45a754 bd4f23a4 bd67149c bd7dcad3 bd87148b bd8d9019
    bd96b162 bd9910e3 bd9decc0 bda580f7 bdb02d88 bdbb8a54 bdcdf908 bdd482d4
    bdd7db8c bde23782 bde5c77c bde965d2 bded12be bdf49946 bdf8735a bdfc5cf5
    be002b2b be043cb5 be0651cf be086f4f be0bab96 be13856d be18343a be1965d4
    be1a99d3 be1bd03d be1d0916 be249260 be287978 be29cbbc be2b20a8 be2c7841
    be2dd28b be308f4b be31f1cc be3797d4 be390874 be3a7bf8 be3bf266 be3d6bc4
    be3ee817 be406766 be436f0f be44f775 be4682ef be49a337 be4e6b54 be5009c9
    be51ab7e be535079 be54f8c2 be56a45e be5bbb6e be5d749e be5f3143 be60f165
    be647c3c be6646fe be68155a be6d964c be6f7355 be71541c be7338a8 be752101
    be78fd39 be7af126 be7ce900 be7ee4cd be80724b be817431 be82781d be837e13
    be848617 be869c59 be88bb05 be89cd8d be8ae23c be8bf917 be8d1222 be8e2d61
    be906a8e be918c85 be92b0c2 be93d749 be9758cf be9888b0 be9aef9e be9c26b4
    be9d603a be9e9c36 be9fdaad bea11ba2 bea25f1d bea638d9 bea8d6f5 beaa29f6
    beab7f9f beacd7f6 beae3300 beaf90c4 beb2548b beb3ba9a beb96f22 bebae374
    bebd176a bebdd4e1 bebf5207 bec011b9 bec0d22b bec9496d beca131c becadd94
    becba8d7 becd41c1 becedde0 becfad26 bed07d3b bed14e20 bed56ef0 bed644ca
    bedd1201 bee16e38 bee4167e bee7ae02 beec3fcb beed2c81 beeff836 bef2cc5a
    bef88e59 befa8168 bf00b992 bf02c083 bf044b14 bf066068 bf087e22 bf0a1a05
    bf0dee12 bf114bb5 bf17156a bf17accc bf19767f bf1be12b bf1e067e bf1e5596
    bf245204 bf24a442 bf273bff bf27e38f bf288bc6 bf2a3334 bf2d37e0 bf2f4296
    bf3e3e38 bf43844c bf43e626 bf4b8101 bf5b2eae bf5dc418 bf5f815d bf65d035
    bf682e92 bf6ce07e bf72bb32 bf78baf0 bf7a8730 bf803d0f bf804312 bf8a1043
    bf929c07 bf9353bd bf9b0074 bfa2482b bfa5a4f1 bfc4b51e bfc89652 bfc8fab6
    bfe34b89 bfe42f47 bfe9988e bff6b9f9 c0409139 c0acfd88 c0b99771 c0ec7326
    c129596f
"""


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__.strip().splitlines()[-1])
    sys.path.insert(0, sys.argv[1])
    import numpy as np
    from gguf import GGUFReader

    pinned = np.array([int(word, 16) for word in PINNED.split()], dtype=np.int64)
    changes, tensors, numbers = [], 0, 0
    for tensor in GGUFReader(sys.argv[2], "r+").tensors:
        if not tensor.name.endswith(".ssm_a"):
            continue
        bits = np.asarray(tensor.data).reshape(-1).view(np.uint32)
        tensors, numbers = tensors + 1, numbers + bits.size
        # All are negative, so near numbers have near bit patterns.
        steps = np.abs(bits.astype(np.int64)[:, None] - pinned[None, :])
        nearest = steps.argmin(axis=1)
        if steps.min(axis=1).max() > MAX_STEPS:
            sys.exit(f"pin-ssm-a: {tensor.name} is not the pinned model's")
        changes.append((bits, pinned[nearest].astype(np.uint32)))
    if (tensors, numbers) != (TENSORS, NUMBERS):
        sys.exit(f"pin-ssm-a: {tensors} tensors, {numbers} numbers; expected {TENSORS}, {NUMBERS}")
    changed = 0
    for bits, wanted in changes:
        changed += int((bits != wanted).sum())
        bits[:] = wanted
    print(f"pin-ssm-a: {changed} of {numbers} numbers set to the pinned last bit", file=sys.stderr)


if __name__ == "__main__":
    main()
