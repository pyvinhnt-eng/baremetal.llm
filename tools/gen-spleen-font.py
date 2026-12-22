#!/usr/bin/env python3
"""Generate Rust const glyph tables from Spleen BDF files.

Spleen 2.1.0 (BSD-2-Clause, Copyright (c) 2018-2024, Frederic Cambus):
https://github.com/fcambus/spleen/releases/download/2.1.0/spleen-2.1.0.tar.gz

Usage:
  python3 tools/gen-spleen-font.py <spleen-8x16.bdf> <spleen-12x24.bdf> \
      <spleen-16x32.bdf> > crates/tui/src/render/font_data.rs

Embedded code points (bounded Phase 14 set):
  * Basic Latin            U+0020..=U+007E
  * Latin-1 Supplement     U+00A0..=U+00FF (punctuation + accented letters)
  * General Punctuation    common quotes/dashes/ellipsis/bullet/euro
  * Box Drawing            U+2500..=U+257F
  * Block Elements         U+2580..=U+259F
  * Replacement glyph      U+FFFD

Spleen 2.1.0 has no en/em dash glyphs; U+2010..=U+2015 are synthesised from
Spleen's own ASCII hyphen and U+2500 full-width rule (no external shapes).
U+FFFD is the project's own replacement glyph (inverse question-mark block).
Anything else falls back to U+FFFD at render time.
"""
import sys

FONT_SPECS = [
    ("SPLEEN_8X16", 8, 16),
    ("SPLEEN_12X24", 12, 24),
    ("SPLEEN_16X32", 16, 32),
]


def parse_bdf(path, width, height):
    glyphs = {}
    in_bitmap = False
    encoding = None
    rows = []
    with open(path, "r", encoding="ascii") as f:
        for raw in f:
            line = raw.strip()
            if line.startswith("ENCODING "):
                encoding = int(line.split()[1])
            elif line.startswith("BBX "):
                parts = line.split()
                if int(parts[1]) != width or int(parts[2]) != height:
                    raise SystemExit(
                        f"{path}: unexpected BBX {parts[1]}x{parts[2]} "
                        f"(want {width}x{height})"
                    )
            elif line == "BITMAP":
                in_bitmap = True
                rows = []
            elif line == "ENDCHAR":
                in_bitmap = False
                if encoding is not None and encoding >= 0:
                    glyphs[encoding] = rows
                encoding = None
            elif in_bitmap:
                rows.append(int(line, 16))
    if width == 12:
        # Spleen 12x24 BDF rows are 16-bit values left-aligned by 4 bits.
        for enc, rows in glyphs.items():
            glyphs[enc] = [r >> 4 for r in rows]
    return glyphs


def codepoint_list():
    cps = []
    cps.extend(range(0x20, 0x7F))
    cps.extend(range(0xA0, 0x100))
    cps.extend(
        [
            0x2010,
            0x2011,
            0x2012,
            0x2013,
            0x2014,
            0x2015,
            0x2016,
            0x2018,
            0x2019,
            0x201C,
            0x201D,
            0x2022,
            0x2026,
            0x2039,
            0x203A,
            0x203C,
            0x20AC,
        ]
    )
    cps.extend(range(0x2500, 0x25A0))
    cps.append(0xFFFD)
    # Sorted and unique (required for binary search at runtime).
    cps = sorted(set(cps))
    return cps


def synthesize(cps, glyphs, width, height):
    """Fill code points Spleen 2.1.0 lacks using only Spleen-derived shapes."""
    import copy

    out = {cp: list(glyphs[cp]) for cp in cps if cp in glyphs}
    hyphen = glyphs[0x2D]
    full_rule = glyphs[0x2500]
    for cp in (0x2010, 0x2011, 0x2012, 0x2013):
        if cp not in out:
            out[cp] = list(hyphen)
    for cp in (0x2014, 0x2015):
        if cp not in out:
            out[cp] = list(full_rule)
    # U+FFFD: solid cell with the '?' shape cut out (own glyph, not Spleen).
    full_mask = (1 << width) - 1
    out[0xFFFD] = [full_mask ^ row for row in glyphs[0x3F]]
    return out


def emit_font(name, out_glyphs, cps, width, height):
    row_bytes = (width + 7) // 8
    values = []
    for cp in cps:
        rows = out_glyphs[cp]
        if len(rows) != height:
            raise SystemExit(f"U+{cp:04X}: got {len(rows)} rows, want {height}")
        for r in rows:
            if not 0 <= r < (1 << width):
                raise SystemExit(f"U+{cp:04X}: row out of {width}-bit range")
            for shift in range((row_bytes - 1) * 8, -1, -8):
                values.append(f"0x{(r >> shift) & 0xFF:02x}")
    out = [
        "#[rustfmt::skip]",
        f"pub static {name}: [u8; {len(values)}] = [",
    ]
    for i in range(0, len(values), 16):
        out.append("    " + ", ".join(values[i : i + 16]) + ",")
    out.append("];")
    return "\n".join(out)


def main():
    if len(sys.argv) != 4:
        raise SystemExit(__doc__)
    cps = codepoint_list()
    fonts = []
    for (name, width, height), path in zip(FONT_SPECS, sys.argv[1:]):
        glyphs = parse_bdf(path, width, height)
        synth = synthesize(cps, glyphs, width, height)
        missing = [cp for cp in cps if cp not in synth]
        if missing:
            raise SystemExit(
                f"{path}: missing {len(missing)} glyphs, first U+{missing[0]:04X}"
            )
        fonts.append((name, width, height, synth))

    print("// @generated by tools/gen-spleen-font.py from Spleen 2.1.0 BDF files.")
    print("// Spleen is Copyright (c) 2018-2024, Frederic Cambus, BSD-2-Clause.")
    print("// See docs/licenses/SPLEEN-LICENSE.txt. Do not edit by hand.")
    print("//")
    print("// Bounded Unicode set: Basic Latin, Latin-1 Supplement, common General")
    print("// Punctuation (U+2010..2015 dash glyphs and U+FFFD are project-authored")
    print("// shapes derived from Spleen glyphs), Box Drawing U+2500..257F and")
    print("// Block Elements U+2580..259F. Rows are packed big-endian, MSB leftmost.")
    print()
    print(f"pub const GLYPH_COUNT: usize = {len(cps)};")
    print(f"pub const FALLBACK_INDEX: usize = {cps.index(0xFFFD)};")
    print()
    out_cps = ", ".join(f"0x{cp:04x}" for cp in cps)
    print("#[rustfmt::skip]")
    print(f"pub static GLYPH_CODEPOINTS: [u32; {len(cps)}] = [")
    for i in range(0, len(cps), 10):
        print("    " + ", ".join(f"0x{cp:04x}" for cp in cps[i : i + 10]) + ",")
    print("];")
    print()
    for name, width, height, glyphs in fonts:
        print(emit_font(name, glyphs, cps, width, height))
        print()


if __name__ == "__main__":
    main()
