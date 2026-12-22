#!/usr/bin/env bash
# Prove default builds never depend on OpenUnifiedNPU (C21-1, C21-2, C21-3).
#
# usage:
#   tools/ci/ounpu-isolation.sh [--root DIR]
#   tools/ci/ounpu-isolation.sh --self-test
#
# The check is static plus `cargo metadata --locked --offline --format-version 1`
# for every default workspace; it never uses the network.  The self-test copies
# tracked manifests/lockfiles into a temp git tree, injects each violation and
# asserts that the checker fails for it.
set -uo pipefail

SELF=$(cd "$(dirname "$0")" && pwd)/$(basename "$0")
REPO_ROOT=$(cd "$(dirname "$0")/../.." && pwd)

if [ "${1:-}" = "--help" ] || [ "${1:-}" = "-h" ]; then
    echo "usage: tools/ci/ounpu-isolation.sh [--root DIR] | --self-test"
    exit 0
fi

PY_DRIVER=$(mktemp "${TMPDIR:-/tmp}/ounpu-isolation-driver.XXXXXX") || exit 1
cat <<'PY' >"$PY_DRIVER"
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

DEPS_NAMES = {"dependencies", "dev-dependencies", "build-dependencies"}


class ParseError(Exception):
    pass


def strip_comment(line):
    quote = None
    escaped = False
    out = []
    for ch in line:
        if escaped:
            out.append(ch)
            escaped = False
            continue
        if quote == '"':
            out.append(ch)
            if ch == "\\":
                escaped = True
            elif ch == quote:
                quote = None
        elif quote == "'":
            out.append(ch)
            if ch == "'":
                quote = None
        else:
            if ch in ('"', "'"):
                quote = ch
                out.append(ch)
            elif ch == "#":
                break
            else:
                out.append(ch)
    return "".join(out)


def split_top_level(text, sep):
    parts = []
    start = 0
    quote = None
    escaped = False
    depth = 0
    for i, ch in enumerate(text):
        if escaped:
            escaped = False
            continue
        if quote == '"':
            if ch == "\\":
                escaped = True
            elif ch == quote:
                quote = None
            continue
        if quote == "'":
            if ch == "'":
                quote = None
            continue
        if ch in ('"', "'"):
            quote = ch
        elif ch in "[{(":
            depth += 1
        elif ch in "]})":
            if depth == 0:
                raise ParseError("unbalanced closing bracket")
            depth -= 1
        elif ch == sep and depth == 0:
            parts.append(text[start:i])
            start = i + 1
    if depth != 0 or quote is not None:
        raise ParseError("unterminated value")
    parts.append(text[start:])
    return parts


def split_assignment(text):
    quote = None
    escaped = False
    depth = 0
    for i, ch in enumerate(text):
        if escaped:
            escaped = False
            continue
        if quote == '"':
            if ch == "\\":
                escaped = True
            elif ch == quote:
                quote = None
            continue
        if quote == "'":
            if ch == "'":
                quote = None
            continue
        if ch in ('"', "'"):
            quote = ch
        elif ch in "[{(":
            depth += 1
        elif ch in "]})":
            depth -= 1
        elif ch == "=" and depth == 0:
            return text[:i], text[i + 1 :]
    raise ParseError("assignment without '='")


def parse_basic_string(text, pos):
    assert text[pos] == '"'
    pos += 1
    out = []
    while pos < len(text):
        ch = text[pos]
        if ch == '"':
            return "".join(out), pos + 1
        if ch == "\\":
            pos += 1
            if pos >= len(text):
                raise ParseError("bad escape")
            esc = text[pos]
            mapping = {
                "b": "\b",
                "t": "\t",
                "n": "\n",
                "f": "\f",
                "r": "\r",
                '"': '"',
                "\\": "\\",
            }
            if esc in mapping:
                out.append(mapping[esc])
            elif esc == "u":
                hexv = text[pos + 1 : pos + 5]
                if len(hexv) != 4:
                    raise ParseError("bad \\u escape")
                out.append(chr(int(hexv, 16)))
                pos += 4
            else:
                out.append(esc)
            pos += 1
            continue
        out.append(ch)
        pos += 1
    raise ParseError("unterminated basic string")


def unquote_key(raw):
    raw = raw.strip()
    if not raw:
        raise ParseError("empty key")
    if raw[0] == '"':
        val, end = parse_basic_string(raw, 0)
        if raw[end:].strip():
            raise ParseError("trailing data after key")
        return val
    if raw[0] == "'":
        end = raw.find("'", 1)
        if end < 0:
            raise ParseError("unterminated literal key")
        return raw[1:end]
    return raw


def parse_value(text):
    text = text.strip()
    if not text:
        return ""
    ch = text[0]
    if ch == '"':
        val, end = parse_basic_string(text, 0)
        rest = text[end:].strip()
        if rest:
            return (val, rest)
        return val
    if ch == "'":
        end = text.find("'", 1)
        if end < 0:
            raise ParseError("unterminated literal string")
        return text[1:end]
    if ch == "[":
        if not text.endswith("]"):
            raise ParseError("unterminated array")
        inner = text[1:-1]
        values = []
        for part in split_top_level(inner, ","):
            if part.strip():
                values.append(parse_value(part))
        return values
    if ch == "{":
        if not text.endswith("}"):
            raise ParseError("unterminated inline table")
        inner = text[1:-1]
        table = {}
        for part in split_top_level(inner, ","):
            if not part.strip():
                continue
            k, v = split_assignment(part)
            key = unquote_key(k)
            set_nested(table, split_key_path(key), parse_value(v))
        return table
    if text in ("true", "false"):
        return text == "true"
    if re.match(r"^-?[0-9]+$", text):
        return int(text)
    return text


def split_key_path(key):
    # Dotted TOML key (including quoted segments).  `key` has already been
    # unquoted as one token only when it contains no top-level dot; this path
    # is used for dotted forms parsed from raw text below.
    return [key]


def parse_dotted_key_text(raw):
    parts = []
    for seg in split_top_level(raw, "."):
        parts.append(unquote_key(seg))
    return parts


def set_nested(table, path, value):
    cur = table
    for part in path[:-1]:
        existing = cur.get(part)
        if not isinstance(existing, dict):
            existing = {}
            cur[part] = existing
        cur = existing
    cur[path[-1]] = value


def parse_manifest_value(raw):
    # Keys in Cargo manifests can be dotted, e.g. `foo.workspace = true`.
    return parse_value(raw)


def parse_toml(text, path):
    sections = {}
    workspace_array_tables = set()
    lines = text.splitlines()
    i = 0
    current = None
    while i < len(lines):
        line = strip_comment(lines[i])
        i += 1
        if not line.strip():
            continue
        stripped = line.strip()
        if stripped.startswith("[["):
            end = stripped.find("]]")
            if end < 0:
                raise ParseError(f"{path}: bad array table header")
            current = None
            continue
        if stripped.startswith("["):
            end = stripped.find("]")
            if end < 0:
                raise ParseError(f"{path}: bad table header")
            header = stripped[1:end]
            header = header.strip()
            # The header may contain quoted segments with dots; split_top_level
            # would treat dots inside quotes correctly, but it also treats
            # brackets specially, so parse it manually with quote awareness.
            parts = []
            start = 0
            quote = None
            for idx, ch in enumerate(header):
                if quote:
                    if ch == quote:
                        quote = None
                elif ch in ('"', "'"):
                    quote = ch
                elif ch == ".":
                    parts.append(unquote_key(header[start:idx]))
                    start = idx + 1
            parts.append(unquote_key(header[start:]))
            current = tuple(parts)
            sections.setdefault(current, {})
            if current == ("workspace",):
                pass
            continue
        if current is None:
            continue
        # Accumulate multiline arrays/inline tables until balanced.
        acc = line
        while True:
            probe = acc
            # Strip comments on continuation lines too.
            try:
                depth = 0
                quote = None
                escaped = False
                for ch in probe:
                    if escaped:
                        escaped = False
                        continue
                    if quote == '"':
                        if ch == "\\":
                            escaped = True
                        elif ch == quote:
                            quote = None
                        continue
                    if quote == "'":
                        if ch == "'":
                            quote = None
                        continue
                    if ch in ('"', "'"):
                        quote = ch
                    elif ch in "[{(":
                        depth += 1
                    elif ch in "]})":
                        depth -= 1
                complete = depth <= 0 and quote is None
            except Exception:
                complete = True
            if complete or i >= len(lines):
                break
            acc += " " + strip_comment(lines[i]).strip()
            i += 1
        if "=" not in acc:
            continue
        kraw, vraw = split_assignment(acc)
        key_parts = parse_dotted_key_text(kraw)
        value = parse_manifest_value(vraw)
        set_nested(sections[current], key_parts, value)
    return {"sections": sections}


def parse_lock(text, path):
    packages = []
    cur = None
    in_package = False
    for lineno, raw in enumerate(text.splitlines(), 1):
        line = strip_comment(raw).strip()
        if not line:
            continue
        if line.startswith("[["):
            if line == "[[package]]":
                cur = {}
                packages.append(cur)
                in_package = True
            else:
                in_package = False
                cur = None
            continue
        if line.startswith("["):
            in_package = False
            cur = None
            continue
        if not in_package or cur is None:
            continue
        if "=" not in line:
            continue
        try:
            k, v = split_assignment(line)
        except ParseError:
            continue
        key = unquote_key(k)
        if key in ("name", "source", "version"):
            try:
                val = parse_value(v)
            except ParseError:
                continue
            if isinstance(val, str):
                cur[key] = val
    return packages


def load_deps(manifest):
    deps = []
    sections = manifest["sections"]
    for sec, values in sections.items():
        if not values:
            continue
        is_dep_table = False
        if sec and sec[-1] in DEPS_NAMES:
            is_dep_table = True
        if sec and sec[0] == "patch":
            is_dep_table = True
        if sec and sec[0] == "replace":
            is_dep_table = True
        if not is_dep_table or not isinstance(values, dict):
            continue
        for key, val in values.items():
            if isinstance(val, dict):
                spec = dict(val)
            elif isinstance(val, str):
                spec = {"version": val}
            else:
                spec = {}
            deps.append((sec, key, spec))
    return deps


def package_name(manifest):
    pkg = manifest["sections"].get(("package",), {})
    if isinstance(pkg, dict) and isinstance(pkg.get("name"), str):
        return pkg["name"]
    return None


def workspace_table(manifest):
    sec = manifest["sections"].get(("workspace",))
    return sec if isinstance(sec, dict) else None


FULL40 = re.compile(r"^[0-9a-fA-F]{40}$")


def is_ounpu_name(name):
    if not name:
        return False
    low = name.lower()
    return (
        low == "openunifiednpu"
        or low == "ounpu"
        or low.startswith("ounpu-")
        or "openunifiednpu" in low
    )


def has_openunified_text(value):
    return isinstance(value, str) and "openunifiednpu" in value.lower()


def resolve_path(manifest_rel, spec):
    p = spec.get("path")
    if not isinstance(p, str):
        return None
    base = os.path.dirname(manifest_rel)
    return os.path.normpath(os.path.join(base, p)).replace(os.sep, "/")


def path_in_integrations(manifest_rel, spec):
    resolved = resolve_path(manifest_rel, spec)
    if resolved is None:
        return False, None
    inside = resolved == "integrations" or resolved.startswith("integrations/")
    return inside, resolved


def collect_manifest_files(root):
    proc = subprocess.run(
        [
            "git",
            "-C",
            root,
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"git ls-files failed in {root}: {proc.stderr.decode('utf-8', 'replace').strip()}"
        )
    names = [n for n in proc.stdout.decode("utf-8", "surrogateescape").split("\0") if n]
    manifests = []
    locks = []
    for rel in names:
        full = os.path.join(root, rel)
        if not os.path.isfile(full):
            continue
        if rel == "Cargo.toml" or rel.endswith("/Cargo.toml"):
            manifests.append(rel)
        elif rel == "Cargo.lock" or rel.endswith("/Cargo.lock"):
            locks.append(rel)
    return sorted(manifests), sorted(locks)


def check_root(root, verbose=True):
    violations = []
    notes = []

    def fail(msg):
        violations.append(msg)
        if verbose:
            print(f"FAIL  ounpu-isolation: {msg}", file=sys.stderr)

    manifests, locks = collect_manifest_files(root)
    if not manifests:
        fail("no Cargo.toml manifests discovered via git ls-files")
        return violations, notes
    parsed = {}
    parsed_locks = {}
    for rel in manifests:
        path = os.path.join(root, rel)
        try:
            with open(path, "r", encoding="utf-8") as handle:
                parsed[rel] = parse_toml(handle.read(), rel)
        except Exception as exc:  # parse errors are isolation failures too
            fail(f"cannot parse {rel}: {exc}")
    for rel in locks:
        path = os.path.join(root, rel)
        try:
            with open(path, "r", encoding="utf-8") as handle:
                parsed_locks[rel] = parse_lock(handle.read(), rel)
        except Exception as exc:
            fail(f"cannot parse {rel}: {exc}")
    if "Cargo.toml" not in parsed:
        fail("root Cargo.toml missing")
        return violations, notes

    integration_manifests = [
        rel for rel in manifests if rel == "integrations" or rel.startswith("integrations/")
    ]
    default_manifests = [
        rel for rel in manifests if rel not in integration_manifests
    ]
    integration_packages = set()
    integration_dirs = set()
    for rel in integration_manifests:
        name = package_name(parsed.get(rel, {"sections": {}}))
        if name:
            integration_packages.add(name)
        parts = rel.split("/")
        if len(parts) >= 3 and parts[0] == "integrations":
            integration_dirs.add(parts[1])
        elif len(parts) >= 2:
            integration_dirs.add(parts[1])

    # (2) root workspace must exclude integrations.
    root_ws = workspace_table(parsed["Cargo.toml"])
    if root_ws is None:
        fail("root Cargo.toml has no [workspace] table")
    else:
        exclude = root_ws.get("exclude", [])
        if not isinstance(exclude, list):
            exclude = []
        exclude_norm = {str(e).strip().strip("/").replace("\\", "/") for e in exclude}
        if "integrations" not in exclude_norm:
            fail("root workspace [workspace].exclude no longer contains \"integrations\"")
        members = root_ws.get("members", [])
        if isinstance(members, list):
            for member in members:
                m = str(member).strip().strip("/").replace("\\", "/")
                if m == "integrations" or m.startswith("integrations/"):
                    fail(
                        f"root workspace [workspace].members includes integration path {member!r}"
                    )

    # (1) anything outside integrations/ must not name OUNPU or integration
    # adapters, including package/dependency keys, package= aliases, git URLs,
    # paths into integrations, and lockfile package entries/sources.
    banned_local = integration_packages | integration_dirs
    for rel in default_manifests:
        m = parsed[rel]
        pname = package_name(m)
        if is_ounpu_name(pname) or (pname and pname in banned_local):
            fail(f"{rel}: package name {pname!r} is OUNPU/integration adapter")
        for sec, key, spec in load_deps(m):
            pkg_alias = spec.get("package") if isinstance(spec.get("package"), str) else None
            for candidate in (key, pkg_alias):
                if candidate and (
                    is_ounpu_name(candidate) or candidate in banned_local
                ):
                    fail(
                        f"{rel}: dependency {key!r} in [{ '.'.join(sec) }] names {candidate!r}"
                    )
            for field in ("git", "registry", "path", "package"):
                val = spec.get(field)
                if has_openunified_text(val):
                    fail(
                        f"{rel}: dependency {key!r} {field} references OpenUnifiedNPU ({val!r})"
                    )
            inside, resolved = path_in_integrations(rel, spec)
            if inside:
                fail(
                    f"{rel}: dependency {key!r} path {resolved!r} points into integrations/"
                )
            elif resolved is not None:
                for part in resolved.split("/"):
                    if part in integration_dirs and part != "":
                        fail(
                            f"{rel}: dependency {key!r} path {resolved!r} references integration directory {part!r}"
                        )
            if isinstance(spec.get("workspace"), bool) and spec.get("workspace"):
                # Inherited dependency + banned key is already caught above;
                # also inspect workspace dependencies in the same manifest
                # (they are parsed as a dependency table and caught there).
                pass
    for rel in locks:
        if rel == "integrations" or rel.startswith("integrations/"):
            continue
        for pkg in parsed_locks.get(rel, []):
            name = pkg.get("name")
            source = pkg.get("source")
            if (name and (is_ounpu_name(name) or name in banned_local)) or has_openunified_text(
                source
            ):
                fail(
                    f"{rel}: lockfile package {name!r} source {source!r} names OUNPU/integration adapter"
                )

    # (3) OUNPU dependencies inside integrations/ must be explicit full-40-hex
    # git rev pins, with no branch/tag/path, consistent across workspaces and
    # matching their lockfiles.
    manifest_revs = {}
    revs = {}
    targets = {}
    workspace_dep_maps = {}
    for rel in integration_manifests:
        parts = rel.split("/")
        unit = "/".join(parts[:2]) if len(parts) >= 3 else "integrations"
        sections = parsed[rel]["sections"]
        wdeps = sections.get(("workspace", "dependencies"), {})
        if isinstance(wdeps, dict):
            workspace_dep_maps.setdefault(unit, {}).update(wdeps)
    for rel in integration_manifests:
        parts = rel.split("/")
        unit = "/".join(parts[:2]) if len(parts) >= 3 else "integrations"
        m = parsed[rel]
        for sec, key, spec in load_deps(m):
            resolved_spec = spec
            if isinstance(spec.get("workspace"), bool) and spec.get("workspace"):
                base = workspace_dep_maps.get(unit, {}).get(key)
                if isinstance(base, dict):
                    resolved_spec = base
                elif isinstance(base, str):
                    resolved_spec = {"version": base}
                else:
                    fail(
                        f"{rel}: dependency {key!r} inherits workspace dependency with no definition"
                    )
                    continue
            pkg_alias = (
                resolved_spec.get("package")
                if isinstance(resolved_spec.get("package"), str)
                else None
            )
            names = [key]
            if pkg_alias:
                names.append(pkg_alias)
            local_adapter = any(n in integration_packages for n in names)
            if local_adapter:
                inside, resolved = path_in_integrations(rel, resolved_spec)
                if not (
                    inside
                    and isinstance(resolved_spec.get("path"), str)
                    and not any(f in resolved_spec for f in ("git", "branch", "tag", "rev"))
                ):
                    fail(
                        f"{rel}: local integration adapter dependency {key!r} must use a path inside integrations/"
                    )
                continue
            git_val = resolved_spec.get("git")
            path_val = resolved_spec.get("path")
            is_external_ounpu = (
                is_ounpu_name(key)
                or (pkg_alias is not None and is_ounpu_name(pkg_alias))
                or has_openunified_text(git_val)
                or has_openunified_text(path_val)
            )
            if not is_external_ounpu:
                continue
            targets[rel] = unit
            for forbidden in ("branch", "tag", "path"):
                if forbidden in resolved_spec:
                    fail(
                        f"{rel}: OUNPU dependency {key!r} uses forbidden {forbidden!r} (must pin full git rev)"
                    )
            if not isinstance(git_val, str) or not git_val:
                fail(
                    f"{rel}: OUNPU dependency {key!r} is not a git dependency with a full 40-hex rev"
                )
            rev = resolved_spec.get("rev")
            if not isinstance(rev, str) or not FULL40.match(rev):
                fail(
                    f"{rel}: OUNPU dependency {key!r} rev {rev!r} is not a full 40-hex git rev"
                )
                continue
            revs.setdefault(rel, set()).add(rev.lower())
            manifest_revs.setdefault(unit, set()).add(rev.lower())

    all_manifest_revs = set()
    for values in manifest_revs.values():
        all_manifest_revs.update(values)
    if len(all_manifest_revs) > 1:
        detail = ", ".join(
            f"{unit}={sorted(v)}" for unit, v in sorted(manifest_revs.items())
        )
        fail(f"integration workspaces pin different OUNPU revs ({detail})")
    if len(all_manifest_revs) == 1:
        expected_rev = next(iter(all_manifest_revs))
        occurrences = {}
        for unit, values in manifest_revs.items():
            for rev in values:
                occurrences.setdefault(rev, []).append(unit)
        notes.append(
            f"integration OUNPU pin rev={expected_rev} workspaces={sorted(occurrences[expected_rev])}"
        )

    # Lockfiles under integrations/: every external OUNPU package source must
    # be git with ?rev=<40hex>#<40hex>, both equal the unit's manifest rev.
    for rel in locks:
        if rel == "integrations" or rel.startswith("integrations/"):
            parts = rel.split("/")
            unit = "/".join(parts[:2]) if len(parts) >= 3 else "integrations"
            unit_revs = manifest_revs.get(unit, set())
            for pkg in parsed_locks.get(rel, []):
                name = pkg.get("name")
                source = pkg.get("source")
                if name in integration_packages:
                    continue
                is_lock_ounpu = (name and is_ounpu_name(name)) or has_openunified_text(
                    source
                )
                if not is_lock_ounpu:
                    continue
                if not unit_revs:
                    fail(
                        f"{rel}: lockfile has OUNPU package {name!r} but its workspace manifest has no manifest OUNPU rev"
                    )
                    continue
                if not isinstance(source, str) or not source.startswith("git+"):
                    fail(
                        f"{rel}: OUNPU lock package {name!r} source {source!r} is not a git source"
                    )
                    continue
                mrev = re.search(r"[?&]rev=([^#&]+)", source)
                hash_part = source.rsplit("#", 1)[1] if "#" in source else None
                if (
                    mrev is None
                    or hash_part is None
                    or not FULL40.match(mrev.group(1))
                    or not FULL40.match(hash_part)
                ):
                    fail(
                        f"{rel}: OUNPU lock package {name!r} source is not pinned by full rev+hash"
                    )
                    continue
                lock_rev = mrev.group(1).lower()
                lock_hash = hash_part.lower()
                if lock_rev != lock_hash:
                    fail(
                        f"{rel}: OUNPU lock package {name!r} ?rev={lock_rev} != #{lock_hash}"
                    )
                for m_rev in unit_revs:
                    if lock_rev != m_rev:
                        fail(
                            f"{rel}: OUNPU lock package {name!r} rev {lock_rev} differs from manifest rev {m_rev}"
                        )

    # Also check manifests that are themselves lockfile workspace members but
    # depend on a local integration package name outside default? Covered above.
    # If an integration workspace has a lockfile but no manifest? handled.

    # (4) cargo metadata --locked --offline for every default workspace must
    # not resolve OUNPU or integration adapter packages.
    default_roots = []
    for rel in default_manifests:
        if rel == "Cargo.toml":
            default_roots.append(rel)
            continue
        # fuzz/ is a nightly-only cargo-fuzz workspace, not a default build;
        # its dependencies are not in the offline cache. Its manifest is still
        # checked statically above, and tools/verify-public.sh checks that no
        # lock file outside integrations/ (fuzz/Cargo.lock included) names
        # OpenUnifiedNPU.
        if rel == "fuzz/Cargo.toml":
            continue
        m = parsed[rel]
        ws = workspace_table(m)
        sibling_lock = os.path.exists(os.path.join(root, os.path.dirname(rel), "Cargo.lock"))
        # Actual default workspaces: workspace table or excluded root with a
        # lockfile (kernel).  Docs repro manifests with [workspace] but no
        # lockfile are not default builds.
        if ws is not None and sibling_lock:
            default_roots.append(rel)
        elif sibling_lock and rel not in default_roots:
            # e.g. kernel/Cargo.toml (excluded from root, no [workspace] table)
            default_roots.append(rel)
    # de-duplicate while keeping order
    seen = set()
    ordered_roots = []
    for rel in default_roots:
        if rel not in seen:
            seen.add(rel)
            ordered_roots.append(rel)
    metadata_checked = 0
    for rel in ordered_roots:
        cmd = [
            "cargo",
            "metadata",
            "--locked",
            "--offline",
            "--format-version",
            "1",
            "--manifest-path",
            os.path.join(root, rel),
        ]
        proc = subprocess.run(
            cmd,
            cwd=root,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        if proc.returncode != 0:
            err = proc.stderr.decode("utf-8", "replace").strip().splitlines()
            first = err[0] if err else f"exit {proc.returncode}"
            fail(f"cargo metadata --locked --offline failed for {rel}: {first}")
            continue
        try:
            meta = json.loads(proc.stdout.decode("utf-8"))
        except Exception as exc:
            fail(f"cargo metadata JSON parse failed for {rel}: {exc}")
            continue
        metadata_checked += 1
        for pkg in meta.get("packages", []):
            name = pkg.get("name")
            source = pkg.get("source")
            if (
                (name and (is_ounpu_name(name) or name in banned_local))
                or has_openunified_text(source)
            ):
                fail(
                    f"cargo metadata for {rel} resolves OUNPU/integration package {name!r} source {source!r}"
                )
        for node_id in meta.get("workspace_members", []):
            # workspace member package ids are covered by packages above, but
            # double-check the id text for adapter names too.
            pkg_name = node_id.split()[0] if isinstance(node_id, str) else ""
            if (
                is_ounpu_name(pkg_name)
                or pkg_name in banned_local
                or has_openunified_text(node_id)
            ):
                fail(
                    f"cargo metadata for {rel} workspace member {node_id!r} is OUNPU/integration adapter"
                )
    if verbose and not violations:
        print(
            f"ounpu-isolation: PASS ({len(manifests)} manifests, {len(locks)} lockfiles, "
            f"{metadata_checked} default workspaces metadata-checked, "
            f"{len(integration_manifests)} integration manifests)"
        )
        for note in notes:
            print(f"ounpu-isolation: {note}")
    return violations, notes


def selftest():
    repo_root = os.environ["OUNPU_REPO_ROOT"]
    self_path = os.environ["OUNPU_SELF"]
    proc = subprocess.run(
        [
            "git",
            "-C",
            repo_root,
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=True,
    )
    names = [n for n in proc.stdout.decode("utf-8", "surrogateescape").split("\0") if n]
    manifest_names = [
        n
        for n in names
        if n == "Cargo.toml" or n.endswith("/Cargo.toml") or n == "Cargo.lock" or n.endswith("/Cargo.lock")
    ]
    with tempfile.TemporaryDirectory(prefix="ounpu-isolation-selftest-") as tmp:
        base = os.path.join(tmp, "base")
        os.makedirs(base)
        for rel in manifest_names:
            src = os.path.join(repo_root, rel)
            if not os.path.isfile(src):
                continue
            dst = os.path.join(base, rel)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copy2(src, dst)
        # Stub targets so cargo metadata --locked --offline works on the
        # manifest-only temp tree (metadata reads manifests/lockfiles only).
        for dirpath, _dirnames, filenames in os.walk(base):
            if "Cargo.toml" in filenames:
                os.makedirs(os.path.join(dirpath, "src"), exist_ok=True)
                for stub in ("lib.rs", "main.rs"):
                    p = os.path.join(dirpath, "src", stub)
                    if not os.path.exists(p):
                        with open(p, "w", encoding="utf-8") as handle:
                            handle.write("")
        subprocess.run(["git", "init", "-q", base], check=True)
        subprocess.run(["git", "-C", base, "add", "-A"], check=True)
        # Ensure there is at least one valid integration workspace fixture to
        # mutate even on a repo with zero integrations.
        base_integration = None
        base_lock = None
        for dirpath, _dirnames, filenames in os.walk(os.path.join(base, "integrations")):
            if "Cargo.toml" in filenames:
                rel = os.path.relpath(os.path.join(dirpath, "Cargo.toml"), base).replace(os.sep, "/")
                if rel.count("/") == 2:
                    base_integration = rel
                    break
        if base_integration is None:
            fixture_dir = os.path.join(base, "integrations", "ounpu-fixture")
            os.makedirs(os.path.join(fixture_dir, "src"), exist_ok=True)
            with open(os.path.join(fixture_dir, "Cargo.toml"), "w", encoding="utf-8") as h:
                h.write(
                    '[workspace]\nresolver = "2"\n\n[package]\nname = "ounpu-fixture-adapter"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n'
                    'ounpu-core = { git = "https://github.com/quanliew28/OpenUnifiedNPU", rev = "' + ("a" * 40) + '" }\n'
                )
            with open(os.path.join(fixture_dir, "src", "lib.rs"), "w", encoding="utf-8") as h:
                h.write("")
            base_integration = "integrations/ounpu-fixture/Cargo.toml"
        # Find the workspace rev from the first valid OUNPU dep in the base tree.
        base_manifest_path = os.path.join(base, base_integration)
        with open(base_manifest_path, "r", encoding="utf-8") as h:
            manifest_text = h.read()
        revs_found = re.findall(r'rev\s*=\s*"([0-9a-fA-F]{40})"', manifest_text)
        if not revs_found:
            # Replace with a fixture so pinning mutations always have a rev.
            fixture_dir = os.path.join(base, "integrations", "ounpu-fixture")
            os.makedirs(os.path.join(fixture_dir, "src"), exist_ok=True)
            with open(os.path.join(fixture_dir, "Cargo.toml"), "w", encoding="utf-8") as h:
                h.write(
                    '[workspace]\nresolver = "2"\n\n[package]\nname = "ounpu-fixture-adapter"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n'
                    'ounpu-core = { git = "https://github.com/quanliew28/OpenUnifiedNPU", rev = "' + ("a" * 40) + '" }\n'
                )
            base_integration = "integrations/ounpu-fixture/Cargo.toml"
            rev = "a" * 40
        else:
            rev = revs_found[0]
        # Ensure a matching lockfile exists for lock-rev mutation tests.
        int_dir = os.path.dirname(base_integration)
        base_lock = os.path.join(int_dir, "Cargo.lock")
        if not os.path.exists(os.path.join(base, base_lock)):
            with open(os.path.join(base, base_lock), "w", encoding="utf-8") as h:
                h.write(
                    "version = 4\n\n[[package]]\nname = \"ounpu-core\"\nversion = \"0.0.1\"\n"
                    f'source = "git+https://github.com/quanliew28/OpenUnifiedNPU?rev={rev}#{rev}"\n'
                )
        subprocess.run(["git", "-C", base, "add", "-A"], check=True)
        case_root = os.path.join(tmp, "case")
        failures = []
        passed_count = [0]

        def run_check(work, env_extra=None):
            env = None
            if env_extra:
                env = dict(os.environ)
                env.update(env_extra)
            return subprocess.run(
                [self_path, "--root", work],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                env=env,
            )

        def fresh():
            if os.path.exists(case_root):
                shutil.rmtree(case_root)
            shutil.copytree(base, case_root)
            return case_root

        def read(work, rel):
            with open(os.path.join(work, rel), "r", encoding="utf-8") as h:
                return h.read()

        def write(work, rel, text):
            path = os.path.join(work, rel)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w", encoding="utf-8") as h:
                h.write(text)

        def insert_after(work, rel, section, line):
            text = read(work, rel)
            lines = text.splitlines()
            out = []
            inserted = False
            for l in lines:
                out.append(l)
                if not inserted and l.strip() == section:
                    out.append(line)
                    inserted = True
            if not inserted:
                raise RuntimeError(f"section {section} not found in {rel}")
            write(work, rel, "\n".join(out) + "\n")

        def expect_fail(name, mutate, env_extra=None):
            work = fresh()
            try:
                mutate(work)
            except Exception as exc:
                failures.append(f"{name}: mutation error: {exc}")
                return
            proc = run_check(work, env_extra=env_extra)
            if proc.returncode == 0:
                failures.append(f"{name}: checker unexpectedly PASSED")
                print(f"SELFTEST FAIL {name}: checker passed")
            else:
                first = ""
                for line in (proc.stderr + proc.stdout).splitlines():
                    if line.strip():
                        first = line.strip()
                        break
                print(f"SELFTEST PASS {name}: failed as expected ({first})")
                passed_count[0] += 1

        def expect_pass(name, mutate=None):
            work = fresh()
            if mutate:
                mutate(work)
            proc = run_check(work)
            if proc.returncode != 0:
                failures.append(f"{name}: checker unexpectedly FAILED: {(proc.stderr + proc.stdout).strip()[:400]}")
                print(f"SELFTEST FAIL {name}: checker failed")
            else:
                print(f"SELFTEST PASS {name}: passed")
                passed_count[0] += 1

        expect_pass("baseline")
        expect_pass(
            "zero-integration-workspaces",
            lambda work: shutil.rmtree(os.path.join(work, "integrations"), ignore_errors=True),
        )

        def add_second_valid(work):
            d = os.path.join(work, "integrations", "ounpu-extra")
            os.makedirs(os.path.join(d, "src"), exist_ok=True)
            write(
                work,
                "integrations/ounpu-extra/Cargo.toml",
                '[workspace]\nresolver = "2"\n\n[package]\nname = "ounpu-extra-adapter"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n'
                f'ounpu-core = {{ git = "https://github.com/quanliew28/OpenUnifiedNPU", rev = "{rev}" }}\n',
            )

        expect_pass("multiple-valid-integration-workspaces", add_second_valid)

        expect_fail(
            "default-root-names-openunifiednpu",
            lambda w: insert_after(
                w,
                "Cargo.toml",
                "[workspace.dependencies]",
                'openunifiednpu = { git = "https://github.com/quanliew28/OpenUnifiedNPU" }',
            ),
        )
        expect_fail(
            "default-kernel-names-ounpu-package",
            lambda w: insert_after(
                w,
                "kernel/Cargo.toml",
                "[dependencies]",
                'ounpu-core = { path = "../OpenUnifiedNPU/crates/ounpu-core" }',
            ),
        )
        expect_fail(
            "default-android-names-integration-adapter",
            lambda w: insert_after(
                w,
                "platform/android/Cargo.toml",
                "[dependencies]",
                'ounpu-android-adapter = { path = "../../integrations/ounpu-android" }',
            ),
        )

        def corrupt_outside_lock(work):
            text = read(work, "Cargo.lock")
            text += '\n[[package]]\nname = "ounpu-core"\nversion = "0.0.1"\n'
            write(work, "Cargo.lock", text)

        expect_fail("default-lock-names-ounpu-package", corrupt_outside_lock)

        def remove_exclude(work):
            text = read(work, "Cargo.toml")
            new = re.sub(
                r'(?m)^exclude\s*=\s*\[[^\]]*\]\s*$',
                'exclude = ["kernel", "platform/android"]',
                text,
                count=1,
            )
            if new == text:
                raise RuntimeError("exclude assignment not found")
            write(work, "Cargo.toml", new)

        expect_fail("root-workspace-stops-excluding-integrations", remove_exclude)

        expect_fail(
            "integration-short-rev",
            lambda w: write(
                w,
                base_integration,
                read(w, base_integration).replace(rev, rev[:7]),
            ),
        )
        expect_fail(
            "integration-branch-instead-of-rev",
            lambda w: write(
                w,
                base_integration,
                read(w, base_integration).replace(f'rev = "{rev}"', 'branch = "main"'),
            ),
        )
        expect_fail(
            "integration-tag-instead-of-rev",
            lambda w: write(
                w,
                base_integration,
                read(w, base_integration).replace(f'rev = "{rev}"', 'tag = "v1.0.0"'),
            ),
        )
        expect_fail(
            "integration-path-instead-of-rev",
            lambda w: write(
                w,
                base_integration,
                read(w, base_integration).replace(
                    f'rev = "{rev}"', 'path = "../OpenUnifiedNPU/crates/ounpu-core"'
                ),
            ),
        )

        def differing_workspace_rev(work):
            other = ("1" if rev.lower() != "1" * 40 else "2") * 40
            d = os.path.join(work, "integrations", "ounpu-extra")
            os.makedirs(os.path.join(d, "src"), exist_ok=True)
            write(
                work,
                "integrations/ounpu-extra/Cargo.toml",
                '[workspace]\nresolver = "2"\n\n[package]\nname = "ounpu-extra-adapter"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n'
                f'ounpu-core = {{ git = "https://github.com/quanliew28/OpenUnifiedNPU", rev = "{other}" }}\n',
            )

        expect_fail("integration-workspaces-pin-different-revs", differing_workspace_rev)

        def lock_rev_differs(work):
            text = read(work, base_lock)
            other = ("2" if rev.lower() != "2" * 40 else "3") * 40
            new = text.replace(f"rev={rev}#{rev}", f"rev={other}#{other}", 1)
            if new == text:
                raise RuntimeError("lock rev pattern not found")
            write(work, base_lock, new)

        expect_fail("integration-lock-rev-differs", lock_rev_differs)

        # (4) Exercise the cargo-metadata resolution check itself with a fake
        # cargo that reports an OUNPU package even though every manifest and
        # lockfile is clean.  Static checks pass; only metadata can fail here.
        fake_bin = os.path.join(tmp, "fakebin")
        os.makedirs(fake_bin, exist_ok=True)
        fake_cargo = os.path.join(fake_bin, "cargo")
        with open(fake_cargo, "w", encoding="utf-8") as handle:
            handle.write(
                "#!/usr/bin/env bash\n"
                "printf '%s\\n' '{\"packages\":[{\"name\":\"ounpu-core\",\"source\":\"git+https://github.com/quanliew28/OpenUnifiedNPU?rev=361cc5230198d683d03e3084a714cbc7526858f2\"}],\"workspace_members\":[]}'\n"
            )
        os.chmod(fake_cargo, 0o755)
        expect_fail(
            "default-metadata-resolves-ounpu-package",
            lambda work: None,
            env_extra={"PATH": fake_bin + os.pathsep + os.environ.get("PATH", "")},
        )

        if failures:
            print("ounpu-isolation self-test: FAIL", file=sys.stderr)
            for failure in failures:
                print(f"  {failure}", file=sys.stderr)
            print(f"selftest: {passed_count[0]} cases passed, {len(failures)} failed")
            return 1
        print(f"ounpu-isolation self-test: PASS ({passed_count[0]} cases)")
        return 0


def main(argv):
    if len(argv) >= 2 and argv[1] == "--self-test":
        return selftest()
    root = argv[1] if len(argv) >= 2 else os.getcwd()
    root = os.path.abspath(root)
    violations, _notes = check_root(root, verbose=True)
    if violations:
        print(f"ounpu-isolation: FAIL ({len(violations)} violation(s))", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
PY
trap 'rm -f "$PY_DRIVER"' EXIT
export OUNPU_SELF="$SELF"
export OUNPU_REPO_ROOT="$REPO_ROOT"

if [ "${1:-}" = "--self-test" ]; then
    python3 "$PY_DRIVER" --self-test
    exit $?
elif [ "${1:-}" = "--root" ]; then
    if [ -z "${2:-}" ]; then
        echo "ounpu-isolation: --root needs a directory" >&2
        exit 2
    fi
    python3 "$PY_DRIVER" "$2"
    exit $?
elif [ -n "${1:-}" ]; then
    echo "ounpu-isolation: unknown argument: $1" >&2
    exit 2
else
    python3 "$PY_DRIVER" "$REPO_ROOT"
    exit $?
fi
