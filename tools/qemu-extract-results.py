#!/usr/bin/env python3
"""Extract and verify BMLLM-RESULT frames from a QEMU serial log.

The kernel `SerialResultSink` writes each exported result as:

    BMLLM-RESULT-BEGIN name=<name> len=<bytes> crc32=0x<hex>
    <base64 payload, wrapped at 76 columns>
    BMLLM-RESULT-END name=<name> crc32=0x<hex>

This tool finds every complete frame, verifies the name, declared byte
length, CRC-32 (IEEE/zlib) and matching END marker, validates JSON files,
and writes the decoded bytes under `benchmarks/results/emulated/` (or
`--out-dir`) with a fresh timestamped file name so existing records are
never overwritten.

Exit status is non-zero if no valid frame is found or any frame is corrupt.
"""

from __future__ import annotations

import argparse
import base64
import binascii
import datetime as _dt
import hashlib
import json
import os
import re
import sys
import zlib
from pathlib import Path

BEGIN_RE = re.compile(
    r"^BMLLM-RESULT-BEGIN name=([A-Za-z0-9][A-Za-z0-9._-]{0,63}) "
    r"len=([0-9]+) crc32=(0x[0-9a-fA-F]+|[0-9]+)\s*$"
)
END_RE = re.compile(
    r"^BMLLM-RESULT-END name=([A-Za-z0-9][A-Za-z0-9._-]{0,63}) "
    r"crc32=(0x[0-9a-fA-F]+|[0-9]+)\s*$"
)


class ExtractError(Exception):
    pass


def parse_crc(text: str) -> int:
    value = int(text, 16) if text.lower().startswith("0x") else int(text, 10)
    if value < 0 or value > 0xFFFFFFFF:
        raise ExtractError(f"crc32 out of range: {text}")
    return value


def parse_frames(text: str):
    lines = text.splitlines()
    frames = []
    i = 0
    while i < len(lines):
        line = lines[i].rstrip("\r")
        m = BEGIN_RE.match(line)
        if not m:
            i += 1
            continue
        name, len_text, crc_text = m.group(1), m.group(2), m.group(3)
        if ".." in name:
            raise ExtractError(f"line {i + 1}: unsafe result name {name!r}")
        expected_len = int(len_text)
        header_crc = parse_crc(crc_text)
        begin_line = i + 1
        i += 1
        payload = []
        end = None
        while i < len(lines):
            current = lines[i].rstrip("\r")
            stripped = current.strip()
            if stripped.startswith("BMLLM-RESULT-BEGIN"):
                raise ExtractError(
                    f"line {i + 1}: BEGIN inside unterminated frame from line {begin_line}"
                )
            em = END_RE.match(stripped)
            if em:
                end = em
                i += 1
                break
            if stripped:
                payload.append(stripped)
            i += 1
        if end is None:
            raise ExtractError(f"line {begin_line}: frame for {name!r} has no END marker")
        end_name = end.group(1)
        end_crc = parse_crc(end.group(2))
        if end_name != name:
            raise ExtractError(
                f"line {begin_line}: END name {end_name!r} does not match BEGIN name {name!r}"
            )
        if end_crc != header_crc:
            raise ExtractError(
                f"line {begin_line}: END crc32 0x{end_crc:08x} does not match header 0x{header_crc:08x}"
            )
        encoded = "".join(payload)
        try:
            data = base64.b64decode(encoded.encode("ascii"), validate=True)
        except (binascii.Error, UnicodeEncodeError) as exc:
            raise ExtractError(f"line {begin_line}: invalid base64 payload: {exc}") from exc
        if len(data) != expected_len:
            raise ExtractError(
                f"line {begin_line}: decoded length {len(data)} != declared {expected_len}"
            )
        actual_crc = zlib.crc32(data) & 0xFFFFFFFF
        if actual_crc != header_crc:
            raise ExtractError(
                f"line {begin_line}: crc32 mismatch: computed 0x{actual_crc:08x}, "
                f"declared 0x{header_crc:08x}"
            )
        if name.endswith(".json"):
            try:
                obj = json.loads(data.decode("utf-8"))
            except Exception as exc:  # noqa: BLE001 - report exact parse failure
                raise ExtractError(f"line {begin_line}: {name} is not valid JSON: {exc}") from exc
            if isinstance(obj, dict) and "schema_version" in obj:
                if obj["schema_version"] not in (1, 2):
                    raise ExtractError(
                        f"line {begin_line}: {name} has schema_version {obj['schema_version']!r}, expected 1 or 2"
                    )
        frames.append(
            {
                "name": name,
                "data": data,
                "crc32": header_crc,
                "line": begin_line,
            }
        )
    return frames


def unique_path(out_dir: Path, name: str) -> Path:
    timestamp = _dt.datetime.now(_dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    base = f"qemu-virt-{timestamp}-{os.getpid()}-{name}"
    candidate = out_dir / base
    suffix = 1
    while candidate.exists():
        candidate = out_dir / f"{base}.{suffix}"
        suffix += 1
    return candidate


def main(argv) -> int:
    repo_root = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(
        description="Extract and CRC-verify framed benchmark results from a QEMU serial log."
    )
    parser.add_argument(
        "log",
        help="QEMU serial log file (e.g. target/qemu-bench.log or target/qemu-shots/tui-serial.log)",
    )
    parser.add_argument(
        "--out-dir",
        default=str(repo_root / "benchmarks" / "results" / "emulated"),
        help="output directory (default: benchmarks/results/emulated)",
    )
    parser.add_argument(
        "--out-file",
        help="exact output path (only allowed when the log contains exactly one frame)",
    )
    parser.add_argument(
        "--boot-image",
        type=Path,
        help="file used to boot this run; record its SHA-256 in extracted schema-v2 benchmarks",
    )
    args = parser.parse_args(argv)

    log_path = Path(args.log)
    try:
        text = log_path.read_text(encoding="utf-8", errors="replace")
    except OSError as exc:
        print(f"qemu-extract-results: cannot read {log_path}: {exc}", file=sys.stderr)
        return 2
    try:
        frames = parse_frames(text)
    except ExtractError as exc:
        print(f"qemu-extract-results: verification failed: {exc}", file=sys.stderr)
        return 1
    if not frames:
        print(f"qemu-extract-results: no BMLLM-RESULT frame found in {log_path}", file=sys.stderr)
        return 1
    if args.out_file and len(frames) != 1:
        print(
            "qemu-extract-results: --out-file requires exactly one frame", file=sys.stderr
        )
        return 2

    image_sha = None
    if args.boot_image:
        try:
            digest = hashlib.sha256()
            with args.boot_image.open("rb") as image:
                for block in iter(lambda: image.read(1024 * 1024), b""):
                    digest.update(block)
            image_sha = digest.hexdigest()
        except OSError as exc:
            print(f"qemu-extract-results: cannot hash {args.boot_image}: {exc}", file=sys.stderr)
            return 2

    out_dir = Path(args.out_dir)
    if args.out_file:
        outputs = [Path(args.out_file)]
        out_dir = outputs[0].parent
    else:
        outputs = [unique_path(out_dir, frame["name"]) for frame in frames]
    out_dir.mkdir(parents=True, exist_ok=True)
    for frame, out_path in zip(frames, outputs):
        data = frame["data"]
        if image_sha and frame["name"].endswith(".json"):
            record = json.loads(data)
            if (isinstance(record, dict) and record.get("schema_version") == 2
                    and isinstance(record.get("provenance"), dict)):
                record["provenance"]["boot_image_sha256"] = {
                    "status": "measured", "value": image_sha,
                }
                data = (json.dumps(record, separators=(",", ":"), ensure_ascii=False) + "\n").encode()
        out_path.write_bytes(data)
        print(
            f"qemu-extract-results: wrote {out_path} ({len(frame['data'])} bytes, "
            f"crc32=0x{frame['crc32']:08x}, name={frame['name']}, log_line={frame['line']})"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
