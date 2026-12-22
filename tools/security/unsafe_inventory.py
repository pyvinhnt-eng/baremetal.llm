#!/usr/bin/env python3
"""Inventory `unsafe` sites in tracked Rust sources and check drift.

Python 3 standard library only. The scanner masks comments and string/char
literals before looking for unsafe constructs, so mentions of `unsafe` in
prose or test data are not counted as sites.

Usage:
    unsafe_inventory.py --json out.json --markdown out.md
    unsafe_inventory.py --check tools/security/unsafe-baseline.json
    unsafe_inventory.py --update-baseline [tools/security/unsafe-baseline.json]
"""

import argparse
import bisect
import json
import os
import re
import subprocess
import sys


KIND_ORDER = [
    "unsafe_block",
    "unsafe_fn",
    "unsafe_impl",
    "unsafe_trait",
    "asm",
    "volatile",
    "raw_ptr",
    "ffi",
    "static_mut",
]


def line_starts(source):
    starts = [0]
    for match in re.finditer("\n", source):
        starts.append(match.end())
    return starts


def offset_to_line(starts, offset):
    # 1-based line number for a 0-based character offset.
    return bisect.bisect_right(starts, offset)


def lex_rust(source):
    """Mask comments and literals while preserving offsets and newlines.

    Returns a dict with:
      masked: source with comments and string/char literals replaced by spaces
      line_comments: list of (line_number, comment_text)
      strings: list of (start_offset, end_offset, raw_token_text)
      starts: line start offsets
    """
    n = len(source)
    starts = line_starts(source)
    out = list(source)
    line_comments = []
    block_comments = []
    strings = []

    def blank(start, end):
        for k in range(start, end):
            if out[k] != "\n":
                out[k] = " "

    def raw_string_at(pos):
        j = pos
        prefix = ""
        if source.startswith("br", pos) or source.startswith("cr", pos):
            prefix = source[pos : pos + 2]
            j = pos + 2
        elif source.startswith("r", pos):
            prefix = "r"
            j = pos + 1
        else:
            return None
        hashes = 0
        while j < n and source[j] == "#":
            hashes += 1
            j += 1
        if j >= n or source[j] != '"':
            return None
        scan = j + 1
        terminator = '"' + ("#" * hashes)
        end = source.find(terminator, scan)
        if end == -1:
            end = n
        else:
            end += len(terminator)
        return (pos, end, source[pos:end])

    def normal_string_at(pos, quote_pos):
        j = quote_pos + 1
        while j < n:
            ch = source[j]
            if ch == "\\":
                j += 2
                continue
            if ch == '"':
                j += 1
                break
            j += 1
        if j > n:
            j = n
        return (pos, j, source[pos:j])

    def char_literal_end(quote_pos):
        if quote_pos + 1 >= n:
            return None
        j = quote_pos + 1
        if source[j] == "\\":
            k = j + 1
            # Escaped char literals are short (`\n`, `\x7f`, `\u{10ffff}`).
            limit = min(n, quote_pos + 16)
            while k < limit and source[k] not in "'\n":
                k += 1
            if k < n and source[k] == "'":
                return k + 1
            return None
        if source[j] in ("'", "\n"):
            return None
        k = j + 1
        if k < n and source[k] == "'":
            return k + 1
        return None

    i = 0
    while i < n:
        ch = source[i]
        if ch == "/" and i + 1 < n and source[i + 1] == "/":
            j = source.find("\n", i)
            if j == -1:
                j = n
            line_comments.append((offset_to_line(starts, i), source[i:j]))
            blank(i, j)
            i = j
            continue
        if ch == "/" and i + 1 < n and source[i + 1] == "*":
            depth = 1
            j = i + 2
            while j < n and depth > 0:
                if source.startswith("/*", j):
                    depth += 1
                    j += 2
                elif source.startswith("*/", j):
                    depth -= 1
                    j += 2
                else:
                    j += 1
            block_comments.append(
                (
                    offset_to_line(starts, i),
                    offset_to_line(starts, max(i, j - 1)),
                    source[i:j],
                )
            )
            blank(i, j)
            i = j
            continue
        if ch == "r" or (ch in ("b", "c") and source.startswith("r", i + 1)):
            token = raw_string_at(i)
            if token is not None:
                start, end, text = token
                strings.append(token)
                blank(start, end)
                i = end
                continue
        if ch in ('"', "b", "c"):
            quote_pos = None
            if ch == '"':
                quote_pos = i
            elif i + 1 < n and source[i + 1] == '"':
                quote_pos = i + 1
            if quote_pos is not None:
                token = normal_string_at(i, quote_pos)
                start, end, text = token
                strings.append(token)
                blank(start, end)
                i = end
                continue
        if ch == "'" or (ch == "b" and i + 1 < n and source[i + 1] == "'"):
            quote_pos = i if ch == "'" else i + 1
            end = char_literal_end(quote_pos)
            if end is not None:
                blank(i, end)
                i = end
                continue
        i += 1

    return {
        "masked": "".join(out),
        "line_comments": line_comments,
        "block_comments": block_comments,
        "strings": strings,
        "starts": starts,
    }


SAFETY_COMMENT_RE = re.compile(r"^//[/!]*\s*SAFETY\s*:")
SAFETY_DOC_RE = re.compile(r"^///+\s*#\s*Safety\b")

PRIMARY_SAFETY_KINDS = ("unsafe_block", "unsafe_impl", "unsafe_fn", "static_mut")
COVERED_KINDS = ("asm", "volatile", "raw_ptr")


def _brace_pairs(masked):
    """Map each opening brace offset to its matching closing brace offset."""
    pairs = {}
    stack = []
    for index, ch in enumerate(masked):
        if ch == "{":
            stack.append(index)
        elif ch == "}":
            if stack:
                pairs[stack.pop()] = index
    return pairs


def _attribute_only_lines(masked, starts):
    """Return 1-based line numbers containing only attributes/whitespace."""
    n = len(masked)
    covered = bytearray(n)
    for match in re.finditer(r"#\s*!?\s*\[", masked):
        open_idx = masked.find("[", match.start())
        depth = 0
        k = open_idx
        while k < n:
            if masked[k] == "[":
                depth += 1
            elif masked[k] == "]":
                depth -= 1
                if depth == 0:
                    k += 1
                    break
            k += 1
        for pos in range(match.start(), min(k, n)):
            covered[pos] = 1
    lines = set()
    for index in range(len(starts)):
        start = starts[index]
        end = starts[index + 1] - 1 if index + 1 < len(starts) else n
        has_non_space = False
        attr_only = True
        for pos in range(start, min(end, n)):
            ch = masked[pos]
            if not ch.isspace():
                has_non_space = True
                if not covered[pos]:
                    attr_only = False
                    break
        if has_non_space and attr_only:
            lines.add(index + 1)
    return lines


def _declarations(masked):
    """Return sorted (offset, display_name) for fn/impl/mod/trait items."""
    decls = []

    def add_simple(pattern):
        for match in re.finditer(pattern, masked):
            decls.append((match.start(), match.group(1)))

    add_simple(r"\bfn[ \t]+(?:r#)?([A-Za-z_][A-Za-z0-9_]*)")
    add_simple(r"\bmod[ \t]+(?:r#)?([A-Za-z_][A-Za-z0-9_]*)")
    add_simple(r"\btrait[ \t]+(?:r#)?([A-Za-z_][A-Za-z0-9_]*)")

    n = len(masked)
    for match in re.finditer(r"\bimpl\b", masked):
        start = match.start()
        prev = masked.rfind("\n", 0, start)
        prefix = masked[prev + 1 : start].rstrip()
        if prefix.endswith(">") or prefix.endswith(":"):
            # `-> impl Trait` return type or a type bound, not an impl block.
            continue
        brace = masked.find("{", match.end())
        semi = masked.find(";", match.end())
        if brace == -1:
            continue
        if semi != -1 and semi < brace:
            continue
        header = masked[match.end() : brace]
        if "=" in header:
            continue
        # Strip generic parameter lists so `impl<T> Foo<T>` becomes `Foo`.
        stripped = []
        depth = 0
        for ch in header:
            if ch == "<":
                depth += 1
                continue
            if ch == ">":
                if depth > 0:
                    depth -= 1
                    continue
            if depth == 0:
                stripped.append(ch)
        text = "".join(stripped)
        where_match = re.search(r"\bwhere\b", text)
        if where_match:
            text = text[: where_match.start()]
        for_match = re.search(r"\bfor\b", text)
        if for_match:
            text = text[for_match.end() :]
        name = None
        for token in re.finditer(r"[A-Za-z_][A-Za-z0-9_]*", text):
            word = token.group(0)
            if word in ("const", "mut", "dyn", "static"):
                continue
            name = word
            break
        if name is not None:
            decls.append((start, name))

    decls.sort(key=lambda pair: pair[0])
    return decls


def _cfg_test_lines(lex):
    """Line numbers covered by items carrying `#[cfg(test)]`."""
    masked = lex["masked"]
    starts = lex["starts"]
    n = len(masked)
    marked = set()
    attr_re = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
    for match in attr_re.finditer(masked):
        attr_line = offset_to_line(starts, match.start())
        i = match.end()
        # Skip extra attributes on the item.
        while True:
            while i < n and masked[i].isspace():
                i += 1
            if masked.startswith("#[", i) or masked.startswith("#![", i):
                close = masked.find("]", i)
                if close == -1:
                    break
                i = close + 1
                continue
            break
        j = i
        paren = 0
        bracket = 0
        while j < n:
            ch = masked[j]
            if ch == "(":
                paren += 1
            elif ch == ")":
                paren = max(0, paren - 1)
            elif ch == "[":
                bracket += 1
            elif ch == "]":
                bracket = max(0, bracket - 1)
            elif paren == 0 and bracket == 0 and ch in "{;":
                break
            j += 1
        if j >= n:
            continue
        if masked[j] == ";":
            end_line = offset_to_line(starts, j)
        else:
            depth = 0
            k = j
            while k < n:
                if masked[k] == "{":
                    depth += 1
                elif masked[k] == "}":
                    depth -= 1
                    if depth == 0:
                        k += 1
                        break
                k += 1
            end_line = offset_to_line(starts, max(j, k - 1))
        for line in range(attr_line, end_line + 1):
            marked.add(line)
    return marked


def _path_is_test(file_path):
    parts = file_path.replace("\\", "/").split("/")
    return any(part in ("tests", "benches", "fuzz") for part in parts)


def detect_sites(source, file_path, crate="", crate_lint="none"):
    """Detect unsafe sites in one Rust source string."""
    lex = lex_rust(source)
    masked = lex["masked"]
    starts = lex["starts"]
    comments_by_line = {}
    for line, text in lex["line_comments"]:
        comments_by_line.setdefault(line, []).append(text)

    test_lines = _cfg_test_lines(lex)
    file_is_test = _path_is_test(file_path)
    decls = _declarations(masked)
    decl_offsets = [pair[0] for pair in decls]
    brace_pairs = _brace_pairs(masked)
    n = len(masked)

    raw_matches = []
    unsafe_block_pattern = re.compile(r"\bunsafe\s*\{")
    block_matches = list(re.finditer(unsafe_block_pattern, masked))
    for match in block_matches:
        raw_matches.append((match.start(), "unsafe_block"))

    unsafe_fn_pattern = re.compile(
        r"\bunsafe[ \t]+(?:extern[ \t]+(?:[A-Za-z_][A-Za-z0-9_-]*[ \t]+)?)?fn\b"
    )
    fn_matches = list(re.finditer(unsafe_fn_pattern, masked))
    for match in fn_matches:
        raw_matches.append((match.start(), "unsafe_fn"))

    def add_matches(pattern, kind, filter_fn=None):
        for match in re.finditer(pattern, masked):
            if filter_fn is not None and not filter_fn(match):
                continue
            raw_matches.append((match.start(), kind))

    add_matches(r"\bunsafe[ \t]+impl\b", "unsafe_impl")
    add_matches(r"\bunsafe[ \t]+trait\b", "unsafe_trait")
    add_matches(r"\b(?:asm|global_asm|naked_asm)\s*!", "asm")
    add_matches(r"\b(?:read_volatile|write_volatile)\b", "volatile")

    def not_ptr_volatile(match):
        text = match.group(0)
        return not text.endswith(("_read_volatile", "_write_volatile")) and text not in (
            "ptr::read_volatile",
            "ptr::write_volatile",
        )

    add_matches(
        r"\b(?:from_raw_parts(?:_mut)?|transmute(?:_copy)?|ptr::(?:copy|write|read)[A-Za-z0-9_]*)\b",
        "raw_ptr",
        not_ptr_volatile,
    )
    add_matches(r"(?<!['\w])static\s+mut\b", "static_mut")

    # FFI: one site per extern "C"/"system" fn or block and per #[no_mangle]
    # item. JNIEnv/jlong mentions and handle casts are not sites.
    add_matches(r"#\s*\[\s*(?:unsafe\s*\(\s*)?no_mangle(?:\s*\))?\s*\]", "ffi")

    string_by_start = {start: (start, end, text) for start, end, text in lex["strings"]}
    for match in re.finditer(r"\bextern\b", masked):
        j = match.end()
        while (
            j < n
            and masked[j].isspace()
            and j not in string_by_start
        ):
            j += 1
        token = string_by_start.get(j)
        if token is None or token[2] not in ('"C"', '"system"'):
            continue
        k = token[1]
        while k < n and masked[k].isspace():
            k += 1
        if k < n and masked[k] == "{":
            raw_matches.append((match.start(), "ffi"))
        elif re.match(r"fn\b", masked[k:]):
            raw_matches.append((match.start(), "ffi"))

    # Ranges of unsafe blocks and unsafe fn bodies, used for covered_by.
    block_ranges = []
    for match in block_matches:
        open_idx = masked.find("{", match.start())
        close_idx = brace_pairs.get(open_idx, n - 1)
        block_ranges.append(
            (open_idx, close_idx, offset_to_line(starts, match.start()))
        )

    fn_ranges = []
    for match in fn_matches:
        j = match.end()
        while j < n and masked[j].isspace():
            j += 1
        # Skip function pointer types such as `unsafe extern "C" fn(...)`:
        # only named functions can have a body to enclose other sites.
        if not (
            j < n
            and (
                masked[j].isalpha()
                or masked[j] == "_"
                or masked.startswith("r#", j)
            )
        ):
            continue
        k = j
        paren = 0
        bracket = 0
        while k < n:
            ch = masked[k]
            if ch == "(":
                paren += 1
            elif ch == ")":
                paren = max(0, paren - 1)
            elif ch == "[":
                bracket += 1
            elif ch == "]":
                bracket = max(0, bracket - 1)
            elif paren == 0 and bracket == 0:
                if ch == "{":
                    close_idx = brace_pairs.get(k, n - 1)
                    fn_ranges.append(
                        (k, close_idx, offset_to_line(starts, match.start()))
                    )
                    break
                if ch == ";":
                    break
            k += 1

    # Lines of contiguous comments/attributes directly above a site.
    raw_lines = source.splitlines()
    masked_lines = masked.splitlines()
    block_comment_lines = set()
    block_doc_heading_lines = set()
    for start_line, end_line, text in lex["block_comments"]:
        for line_number in range(start_line, end_line + 1):
            block_comment_lines.add(line_number)
        if (text.startswith("/**") or text.startswith("/*!")) and re.search(
            r"#\s*Safety\b", text
        ):
            for line_number in range(start_line, end_line + 1):
                block_doc_heading_lines.add(line_number)
    comment_lines = set(comments_by_line) | block_comment_lines
    attr_only_lines = _attribute_only_lines(masked, starts)

    def is_block_line(line_number):
        if line_number < 1 or line_number > len(raw_lines):
            return False
        if line_number in attr_only_lines:
            return True
        if line_number not in comment_lines:
            return False
        masked_line = masked_lines[line_number - 1] if line_number - 1 < len(masked_lines) else ""
        return masked_line.strip() == ""

    def safety_for_site(line, kind):
        block_lines = []
        check = line - 1
        while is_block_line(check):
            block_lines.append(check)
            check -= 1
        has_safety = False
        has_doc_heading = False
        for check_line in block_lines + [line]:
            for comment in comments_by_line.get(check_line, []):
                if SAFETY_COMMENT_RE.match(comment):
                    has_safety = True
                if SAFETY_DOC_RE.match(comment):
                    has_doc_heading = True
            if check_line in block_doc_heading_lines:
                has_doc_heading = True
        if kind == "unsafe_fn" and has_doc_heading:
            has_safety = True
        return has_safety

    seen = set()
    sites = []
    for offset, kind in raw_matches:
        key = (offset, kind)
        if key in seen:
            continue
        seen.add(key)
        line = offset_to_line(starts, offset)
        line_end = starts[line] - 1 if line < len(starts) else n - 1
        idx = bisect.bisect_right(decl_offsets, offset) - 1
        enclosing = decls[idx][1] if idx >= 0 else ""
        if kind in ("unsafe_fn", "unsafe_impl", "unsafe_trait") or kind == "ffi":
            next_idx = idx + 1
            while next_idx < len(decls) and decls[next_idx][0] <= line_end:
                decl_offset, decl_name = decls[next_idx]
                if offset_to_line(starts, decl_offset) == line:
                    same_line = masked[offset:decl_offset]
                    if kind != "ffi" or "extern" in same_line:
                        enclosing = decl_name
                        break
                next_idx += 1

        covered_by = None
        if kind in COVERED_KINDS or kind == "ffi":
            candidates = []
            for open_idx, close_idx, site_line in block_ranges:
                if open_idx < offset < close_idx:
                    candidates.append((open_idx, site_line))
            for open_idx, close_idx, site_line in fn_ranges:
                if open_idx < offset < close_idx:
                    candidates.append((open_idx, site_line))
            if candidates:
                covered_by = max(candidates, key=lambda pair: pair[0])[1]

        has_safety = safety_for_site(line, kind)
        if kind == "ffi":
            safety_status = "n/a"
            missing_safety = False
        elif kind in COVERED_KINDS:
            if covered_by is not None:
                safety_status = "covered"
                missing_safety = False
            elif has_safety:
                safety_status = "safety"
                missing_safety = False
            else:
                safety_status = "missing"
                missing_safety = True
        elif kind in PRIMARY_SAFETY_KINDS:
            if has_safety:
                safety_status = "safety"
                missing_safety = False
            else:
                safety_status = "missing"
                missing_safety = True
        else:
            safety_status = "n/a"
            missing_safety = False

        is_test = file_is_test or line in test_lines
        sites.append(
            {
                "file": file_path,
                "line": line,
                "kind": kind,
                "enclosing_item": enclosing,
                "has_safety": has_safety,
                "covered_by": covered_by,
                "safety_status": safety_status,
                "missing_safety": missing_safety,
                "test": is_test,
                "crate": crate,
                "crate_lint": crate_lint,
            }
        )

    sites.sort(
        key=lambda s: (
            s["file"],
            s["line"],
            KIND_ORDER.index(s["kind"]),
            s["enclosing_item"],
            s["kind"],
        )
    )
    return sites


LINT_ATTR_RE = re.compile(
    r"#!\s*\[\s*(forbid|deny)\s*\([^]]*\bunsafe_code\b[^]]*\]"
)


def _git_tracked(root, pathspec):
    proc = subprocess.run(
        ["git", "-C", root, "ls-files", "-z", "--", pathspec],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if proc.returncode != 0:
        sys.stderr.write(proc.stderr.decode("utf-8", "replace"))
        raise SystemExit(2)
    names = [part.decode("utf-8", "surrogateescape") for part in proc.stdout.split(b"\0")]
    return [name for name in names if name]


def _crate_dir_for(file_path, cargo_dirs):
    directory = os.path.dirname(file_path).replace(os.sep, "/")
    while True:
        if directory in cargo_dirs:
            return directory
        if directory in ("", "."):
            return "."
        parent = os.path.dirname(directory)
        directory = parent if parent else "."


def _crate_root_files(root, cargo_rel):
    crate_dir = os.path.dirname(cargo_rel)
    candidates = {"src/lib.rs", "src/main.rs"}
    cargo_path = os.path.join(root, cargo_rel)
    try:
        with open(cargo_path, "r", encoding="utf-8", errors="replace") as handle:
            text = handle.read()
    except OSError:
        text = ""
    for match in re.finditer(r'\bpath\s*=\s*"([^"]+\.rs)"', text):
        candidates.add(match.group(1))
    roots = []
    for candidate in sorted(candidates):
        rel = os.path.normpath(os.path.join(crate_dir, candidate)).replace(os.sep, "/")
        if rel.startswith("./"):
            rel = rel[2:]
        roots.append(rel)
    return roots


def _lint_for_crate(root, crate_dir, cargo_rel):
    lints = set()
    for rel in _crate_root_files(root, cargo_rel):
        path = os.path.join(root, rel)
        if not os.path.isfile(path):
            continue
        with open(path, "r", encoding="utf-8", errors="replace") as handle:
            source = handle.read()
        masked = lex_rust(source)["masked"]
        for match in LINT_ATTR_RE.finditer(masked):
            lints.add(match.group(1))
    if "forbid" in lints:
        return "#![forbid(unsafe_code)]"
    if "deny" in lints:
        return "#![deny(unsafe_code)]"
    return "none"


def scan_repository(root):
    root = os.path.abspath(root)
    rs_files = _git_tracked(root, "*.rs")
    cargo_files = _git_tracked(root, "*Cargo.toml")
    cargo_dirs = set()
    crate_cargo = {}
    for cargo_rel in cargo_files:
        crate_dir = os.path.dirname(cargo_rel).replace(os.sep, "/") or "."
        cargo_dirs.add(crate_dir)
        crate_cargo[crate_dir] = cargo_rel

    crate_lints = {}
    for crate_dir in sorted(crate_cargo):
        crate_lints[crate_dir] = _lint_for_crate(root, crate_dir, crate_cargo[crate_dir])

    sites = []
    crates_with_files = set()
    for rel in sorted(rs_files):
        crate_dir = _crate_dir_for(rel, cargo_dirs)
        crates_with_files.add(crate_dir)
        lint = crate_lints.get(crate_dir, "none")
        path = os.path.join(root, rel)
        try:
            with open(path, "r", encoding="utf-8", errors="replace") as handle:
                source = handle.read()
        except OSError as exc:
            sys.stderr.write("cannot read %s: %s\n" % (rel, exc))
            continue
        sites.extend(detect_sites(source, rel, crate=crate_dir, crate_lint=lint))

    for crate_dir in crates_with_files:
        crate_lints.setdefault(crate_dir, "none")
    return sites, crate_lints, sorted(crates_with_files)


def empty_counts():
    return {kind: 0 for kind in KIND_ORDER}


def summarize_crates(sites, crate_lints, crates):
    summary = {}
    for crate in sorted(set(crates) | set(crate_lints)):
        summary[crate] = {
            "lint": crate_lints.get(crate, "none"),
            "counts": empty_counts(),
            "missing_safety": 0,
            "test": 0,
            "total": 0,
        }
    for site in sites:
        crate = site.get("crate") or "."
        entry = summary.setdefault(
            crate,
            {
                "lint": site.get("crate_lint", "none"),
                "counts": empty_counts(),
                "missing_safety": 0,
                "test": 0,
                "total": 0,
            },
        )
        entry["counts"][site["kind"]] += 1
        entry["total"] += 1
        if site["missing_safety"]:
            entry["missing_safety"] += 1
        if site["test"]:
            entry["test"] += 1
    # Ensure counts always carry every kind in KIND_ORDER.
    return summary


def summarize_files(sites):
    files = {}
    for site in sites:
        path = site["file"]
        entry = files.setdefault(
            path,
            {
                "crate": site.get("crate") or ".",
                "counts": empty_counts(),
                "missing_safety": 0,
                "test": 0,
                "total": 0,
            },
        )
        entry["counts"][site["kind"]] += 1
        entry["total"] += 1
        if site["missing_safety"]:
            entry["missing_safety"] += 1
        if site["test"]:
            entry["test"] += 1
    return {path: files[path] for path in sorted(files)}


def crate_display_name(crate):
    return "(workspace root)" if crate in ("", ".") else crate


def render_markdown(sites, crate_lints, crates):
    crate_summary = summarize_crates(sites, crate_lints, crates)
    file_summary = summarize_files(sites)
    test_total = sum(1 for site in sites if site["test"])
    missing_total = sum(1 for site in sites if site["missing_safety"])

    lines = []
    lines.append("# Unsafe inventory (generated)")
    lines.append("")
    lines.append(
        "Generated by `tools/security/unsafe_inventory.py` from tracked `*.rs` files. "
        "Do not edit by hand; regenerate with `python3 tools/security/unsafe_inventory.py "
        "--markdown docs/phase23.1/unsafe-inventory-generated.md`."
    )
    lines.append("")
    lines.append(
        "- Total sites: %d (test sites: %d, missing SAFETY: %d)"
        % (len(sites), test_total, missing_total)
    )
    lines.append("")
    lines.append("## Summary per crate")
    lines.append("")
    lines.append(
        "Counts include test and non-test sites; `Missing SAFETY` counts "
        "`unsafe_block`, `unsafe_impl`, `unsafe_fn` and `static_mut` sites without "
        "a SAFETY comment or `# Safety` doc heading, plus `asm`/`volatile`/`raw_ptr` "
        "sites outside any unsafe block or unsafe fn without SAFETY. Covered sites "
        "report `covered_by` in JSON; FFI declarations are `n/a`."
    )
    lines.append("")
    header = ["Crate", "Lint"] + KIND_ORDER + ["Missing SAFETY", "Test sites", "Total"]
    lines.append("| " + " | ".join(header) + " |")
    lines.append("|" + "|".join(["---"] * len(header)) + "|")
    totals = empty_counts()
    total_missing = 0
    total_test = 0
    total_all = 0
    for crate in sorted(crate_summary):
        entry = crate_summary[crate]
        row = [crate_display_name(crate), "`%s`" % entry["lint"]]
        for kind in KIND_ORDER:
            row.append(str(entry["counts"][kind]))
            totals[kind] += entry["counts"][kind]
        row.extend([str(entry["missing_safety"]), str(entry["test"]), str(entry["total"])])
        lines.append("| " + " | ".join(row) + " |")
        total_missing += entry["missing_safety"]
        total_test += entry["test"]
        total_all += entry["total"]
    total_row = ["**Total**", ""] + [str(totals[kind]) for kind in KIND_ORDER]
    total_row.extend([str(total_missing), str(total_test), str(total_all)])
    lines.append("| " + " | ".join(total_row) + " |")
    lines.append("")
    lines.append("## Per-file")
    lines.append("")
    lines.append("Files with no unsafe sites are omitted. `Test` is `yes` when every site in the file is test code, `mixed` when only some are, and `no` otherwise.")
    lines.append("")
    header = ["File", "Crate"] + KIND_ORDER + ["Missing SAFETY", "Test"]
    lines.append("| " + " | ".join(header) + " |")
    lines.append("|" + "|".join(["---"] * len(header)) + "|")
    for path in sorted(file_summary):
        entry = file_summary[path]
        if entry["total"] == entry["test"] and entry["total"] > 0:
            test_label = "yes"
        elif entry["test"] > 0:
            test_label = "mixed"
        else:
            test_label = "no"
        row = [path, crate_display_name(entry["crate"])]
        for kind in KIND_ORDER:
            row.append(str(entry["counts"][kind]))
        row.extend([str(entry["missing_safety"]), test_label])
        lines.append("| " + " | ".join(row) + " |")
    lines.append("")
    return "\n".join(lines)


def build_json_payload(sites, crate_lints, crates):
    crate_summary = summarize_crates(sites, crate_lints, crates)
    return {
        "schema": 1,
        "summary": {
            "total_sites": len(sites),
            "test_sites": sum(1 for site in sites if site["test"]),
            "missing_safety": sum(1 for site in sites if site["missing_safety"]),
            "kinds": KIND_ORDER,
        },
        "crates": {crate: crate_summary[crate] for crate in sorted(crate_summary)},
        "sites": sites,
    }


def baseline_from_sites(sites):
    files = {}
    for site in sites:
        if site["test"]:
            continue
        path = site["file"]
        entry = files.setdefault(path, {"counts": {}, "missing_safety": {}})
        kind = site["kind"]
        entry["counts"][kind] = entry["counts"].get(kind, 0) + 1
        if site["missing_safety"]:
            entry["missing_safety"][kind] = entry["missing_safety"].get(kind, 0) + 1
    ordered = {}
    for path in sorted(files):
        entry = files[path]
        ordered[path] = {
            "counts": {k: entry["counts"][k] for k in sorted(entry["counts"])},
            "missing_safety": {
                k: entry["missing_safety"][k] for k in sorted(entry["missing_safety"])
            },
        }
    return {"schema": 1, "files": ordered}


def _missing_total(mapping):
    if isinstance(mapping, dict):
        return sum(int(value) for value in mapping.values())
    return int(mapping or 0)


def _format_counts(counts):
    return ", ".join("%s=%d" % (kind, counts[kind]) for kind in sorted(counts))


def evaluate_drift(sites, baseline):
    """Compare current non-test sites with a baseline.

    Returns (failures, notes) as lists of message strings.
    """
    current = baseline_from_sites(sites)
    base_files = baseline.get("files", {}) if isinstance(baseline, dict) else {}
    if not isinstance(base_files, dict):
        raise ValueError("baseline 'files' must be an object")
    current_files = current["files"]
    failures = []
    notes = []
    for path in sorted(set(base_files) | set(current_files)):
        base = base_files.get(path)
        cur = current_files.get(path)
        if base is None:
            failures.append(
                "new unsafe file: %s (%s)"
                % (path, _format_counts(cur["counts"]))
            )
            continue
        if not isinstance(base, dict):
            raise ValueError("baseline entry for %s must be an object" % path)
        base_counts = base.get("counts", {})
        cur_counts = cur["counts"] if cur else {}
        if not isinstance(base_counts, dict):
            raise ValueError("baseline counts for %s must be an object" % path)
        for kind in sorted(set(base_counts) | set(cur_counts)):
            before = int(base_counts.get(kind, 0))
            after = int(cur_counts.get(kind, 0))
            if after > before:
                failures.append(
                    "increase: %s: %s %d -> %d (+%d)"
                    % (path, kind, before, after, after - before)
                )
            elif after < before:
                notes.append(
                    "decrease: %s: %s %d -> %d (-%d)"
                    % (path, kind, before, after, before - after)
                )
        base_missing = _missing_total(base.get("missing_safety", {}))
        cur_missing = _missing_total(cur["missing_safety"] if cur else {})
        if cur_missing > base_missing:
            failures.append(
                "missing SAFETY increase: %s: %d -> %d (+%d)"
                % (path, base_missing, cur_missing, cur_missing - base_missing)
            )
        elif cur_missing < base_missing:
            notes.append(
                "missing SAFETY decrease: %s: %d -> %d (-%d)"
                % (path, base_missing, cur_missing, base_missing - cur_missing)
            )
    return failures, notes


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=".", help="repository root (default: cwd)")
    parser.add_argument("--json", metavar="PATH", help="write machine-readable inventory")
    parser.add_argument("--markdown", metavar="PATH", help="write Markdown inventory")
    drift = parser.add_mutually_exclusive_group()
    drift.add_argument(
        "--check",
        metavar="BASELINE",
        help="compare non-test counts with a baseline and exit 1 on increases",
    )
    drift.add_argument(
        "--update-baseline",
        nargs="?",
        const="",
        metavar="PATH",
        help="rewrite the per-file baseline (default: tools/security/unsafe-baseline.json)",
    )
    args = parser.parse_args(argv)

    root = os.path.abspath(args.root)
    sites, crate_lints, crates = scan_repository(root)
    if args.json:
        payload = build_json_payload(sites, crate_lints, crates)
        with open(args.json, "w", encoding="utf-8") as handle:
            json.dump(payload, handle, indent=2, sort_keys=False)
            handle.write("\n")
    if args.markdown:
        with open(args.markdown, "w", encoding="utf-8") as handle:
            handle.write(render_markdown(sites, crate_lints, crates))

    if args.update_baseline is not None:
        path = args.update_baseline
        if not path:
            path = os.path.join(root, "tools", "security", "unsafe-baseline.json")
        baseline = baseline_from_sites(sites)
        with open(path, "w", encoding="utf-8") as handle:
            json.dump(baseline, handle, indent=2, sort_keys=False)
            handle.write("\n")
        print(
            "unsafe baseline updated: %d files with non-test unsafe sites"
            % len(baseline["files"])
        )
        return 0

    if args.check:
        try:
            with open(args.check, "r", encoding="utf-8") as handle:
                baseline = json.load(handle)
            failures, notes = evaluate_drift(sites, baseline)
        except (OSError, ValueError, json.JSONDecodeError, TypeError) as exc:
            print("unsafe baseline error: %s" % exc, file=sys.stderr)
            return 2
        for note in notes:
            print("note: %s" % note)
        for failure in failures:
            print("FAIL: %s" % failure)
        if failures:
            print("unsafe inventory drift: FAIL (%d increase(s))" % len(failures))
            return 1
        print("unsafe inventory drift: OK")
        return 0

    print(
        "unsafe inventory: %d sites (%d test, %d missing SAFETY)"
        % (
            len(sites),
            sum(1 for site in sites if site["test"]),
            sum(1 for site in sites if site["missing_safety"]),
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
