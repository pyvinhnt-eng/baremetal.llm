#!/usr/bin/env python3
"""Compiles the kernels and writes versioned packages. Layout: crates/adreno-package.

  pack.py build <tooldir> <builddir> <outdir>
  pack.py code <package> <out.code>      extract the instruction bytes
"""
import hashlib
import json
import os
import pathlib
import struct
import subprocess
import sys
import zlib

MAGIC = b"BMAK"
VERSION = 1
HEADER = struct.Struct("<4sHHIIIIIIIIIIIHHHHHHHHIIIBBHHHHHIIHH32s32s")
FLAGS = ["double_threadsize", "merged_regs", "early_preamble", "has_barrier", "pvt_per_wave"]
NUMERIC = {"int32": 1, "f32": 2, "unfused_mad": 4}
KIND = {"ptr_i32": (1, 1, 8), "ptr_f32": (1, 2, 8), "u32": (2, 3, 4)}  # kind, elem, size
ACCESS = {"r": 1, "w": 2, "rw": 3}


def compiler_revision(tool):
    """SHA-256 over everything that decides the generated code."""
    h = hashlib.sha256()
    files = ["fetch-mesa.sh", "build.sh", "pack.py", "requirements.txt"]
    files += sorted("patches/" + p.name for p in (tool / "patches").glob("*.patch"))
    files += sorted("compiler/" + p.name for p in (tool / "compiler").iterdir())
    for f in files:
        data = (tool / f).read_bytes()
        h.update(f.encode() + b"\0" + str(len(data)).encode() + b"\0" + data)
    return h.digest()


def package(meta, code, params, numeric, source_hash, rev):
    members = {m["name"]: m for m in meta["push_members"]}
    textures = meta.get("textures", [])
    if [m["name"] for m in meta["push_members"]] != [p[0] for p in params if p[1] != "tex_u32"] \
            or textures != [p[0] for p in params if p[1] == "tex_u32"]:
        sys.exit("manifest params differ from the shader push block: %s" % members)
    table = b""
    for name, type_name, access in params:
        if type_name == "tex_u32":  # offset is the texture slot; 16-byte texels
            table += struct.pack("<HBBBBH", textures.index(name), 3, 3, 1, 4, 0)
            continue
        m = members[name]
        kind, elem, size = KIND[type_name]
        if m["size"] != size:
            sys.exit("size of %s differs from manifest" % m["name"])
        align_log2 = 2 if kind == 1 else 0  # required buffer alignment: 4 bytes
        table += struct.pack("<HBBBBH", m["offset"], kind, elem, ACCESS[access], align_log2, 0)
    imm = struct.pack("<%dI" % len(meta["immediates"]), *meta["immediates"])
    code_off = HEADER.size
    imm_off = code_off + len(code)
    par_off = imm_off + len(imm)
    total = par_off + len(table)
    flags = sum(1 << i for i, k in enumerate(FLAGS) if meta[k])
    fields = [
        MAGIC, VERSION, HEADER.size, total, 0, meta["gpu_gen"], meta["gpu_id"],
        flags, sum(NUMERIC[n] for n in numeric),
        code_off, len(code), meta["instr_count"], 0, meta["instrlen"],
        meta["full_regs"], meta["half_regs"], meta["branchstack"], meta["constlen_vec4"],
        meta["local_size_x"], meta["local_size_y"], meta["local_size_z"], 0,
        meta["shared_bytes"], meta["pvt_bytes_per_fiber"], meta["instr_align_bytes"],
        meta["local_id_regid"], meta["workgroup_id_regid"], 0,
        meta["push_const_dword"], meta["push_bytes"],
        meta["imm_const_dword"], len(meta["immediates"]), imm_off,
        par_off, len(params), 0, source_hash, rev,
    ]
    blob = bytearray(HEADER.pack(*fields) + code + imm + table)
    struct.pack_into("<I", blob, 12, zlib.crc32(blob))
    return bytes(blob)


def build(tool, bdir, out):
    rev = compiler_revision(tool)
    glslang = bdir / "prefix/bin/glslang"
    cc = bdir / "mesa-build/src/freedreno/offline/adreno-offline"
    disasm = bdir / "mesa-build/src/freedreno/isa/ir3-disasm"
    work = bdir / "work"
    work.mkdir(exist_ok=True)
    sums = []
    for k in json.loads((tool / "manifests/kernels.json").read_text())["kernels"]:
        name = k["name"]
        src = tool / "examples" / (name + ".comp")
        spv, code_file, meta_file = (work / (name + e) for e in (".spv", ".code", ".json"))
        subprocess.run([glslang, "--target-env", "vulkan1.2", "-V", "--quiet", "-o", spv, src], check=True)
        env = dict(os.environ)
        if "debug" in k:  # probe variants only: forced nops and syncs
            env["IR3_SHADER_DEBUG"] = k["debug"]
        subprocess.run([cc, spv, code_file, meta_file], check=True, env=env)
        meta = json.loads(meta_file.read_text())
        source_hash = hashlib.sha256(src.read_bytes()).digest()
        pkg = package(meta, code_file.read_bytes(), k["params"], k["numeric"], source_hash, rev)
        (out / (name + ".akp")).write_bytes(pkg)
        # Independent check: Mesa's own disassembler, run on the packaged bytes.
        extract(out / (name + ".akp"), work / (name + ".packaged"))
        asm = subprocess.run([disasm, "-g", "FD650", work / (name + ".packaged")],
                             check=True, capture_output=True).stdout
        (out / (name + ".asm")).write_bytes(asm)
        meta["source_sha256"] = source_hash.hex()
        meta["compiler_revision"] = rev.hex()
        meta["package_bytes"] = len(pkg)
        (out / (name + ".json")).write_text(json.dumps(meta, indent=2) + "\n")
        sums.append("%s  %s.akp\n" % (hashlib.sha256(pkg).hexdigest(), name))
        print("%-9s %4d instr  %d full regs  constlen %d" %
              (name, meta["instr_count"], meta["full_regs"], meta["constlen_vec4"]))
    (out / "SHA256SUMS").write_text("".join(sums))


def extract(pkg_path, out_path):
    blob = pathlib.Path(pkg_path).read_bytes()
    h = HEADER.unpack_from(blob)
    pathlib.Path(out_path).write_bytes(blob[h[9]:h[9] + h[10]])


if __name__ == "__main__":
    if sys.argv[1:2] == ["build"] and len(sys.argv) == 5:
        build(*(pathlib.Path(a) for a in sys.argv[2:]))
    elif sys.argv[1:2] == ["code"] and len(sys.argv) == 4:
        extract(sys.argv[2], sys.argv[3])
    else:
        sys.exit(__doc__)
