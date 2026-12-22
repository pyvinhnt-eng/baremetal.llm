#!/usr/bin/env python3
"""Shared manifest parsing and pattern matching for public export tools.

The manifest is TOML. Only a small subset is needed (tables, `[[exclude]]`,
`[[forbidden]]`, string/bool/int values), so this parser works with Python 3.9
without third-party modules while remaining strict about unknown sections.
"""
from __future__ import annotations

import fnmatch
import json
import re

TOOL_VERSION = "1.0.0"

PRIVATE_KEY_RE = re.compile(
    rb"-----BEGIN (?:[A-Z0-9 ]+ )?PRIVATE KEY(?: BLOCK)?-----"
)


class PolicyError(Exception):
    pass


def _strip_comment(line: str) -> str:
    out = []
    in_quote = False
    escaped = False
    for ch in line:
        if in_quote:
            out.append(ch)
            if escaped:
                escaped = False
            elif ch == "\\":
                escaped = True
            elif ch == '"':
                in_quote = False
        else:
            if ch == '"':
                in_quote = True
                out.append(ch)
            elif ch == "#":
                break
            else:
                out.append(ch)
    return "".join(out)


def _parse_value(text: str, lineno: int):
    if text == "true":
        return True
    if text == "false":
        return False
    if text.startswith('"'):
        try:
            value = json.loads(text)
        except ValueError as exc:
            raise PolicyError("line %d: invalid string: %s" % (lineno, exc))
        if not isinstance(value, str):
            raise PolicyError("line %d: expected string" % lineno)
        return value
    try:
        return int(text)
    except ValueError:
        raise PolicyError("line %d: unsupported value %r" % (lineno, text))


def parse_manifest(path: str) -> dict:
    """Parse public-manifest.toml and return a normalized policy dict."""
    options = {}
    excludes = []
    forbidden = []
    version = None
    section = None
    current = None

    try:
        fh = open(path, "r", encoding="utf-8")
    except OSError as exc:
        raise PolicyError("cannot read manifest %s: %s" % (path, exc))

    with fh:
        for lineno, raw in enumerate(fh, 1):
            line = _strip_comment(raw).strip()
            if not line:
                continue
            if line.startswith("[["):
                if not line.endswith("]]"):
                    raise PolicyError("line %d: malformed table header" % lineno)
                name = line[2:-2].strip()
                if name == "exclude":
                    current = {}
                    excludes.append(current)
                    section = "exclude"
                elif name == "forbidden":
                    current = {}
                    forbidden.append(current)
                    section = "forbidden"
                else:
                    raise PolicyError("line %d: unknown table [[%s]]" % (lineno, name))
                continue
            if line.startswith("["):
                if not line.endswith("]"):
                    raise PolicyError("line %d: malformed table header" % lineno)
                name = line[1:-1].strip()
                if name != "options":
                    raise PolicyError("line %d: unknown table [%s]" % (lineno, name))
                section = "options"
                current = None
                continue
            if "=" not in line:
                raise PolicyError("line %d: expected key = value" % lineno)
            key, raw_value = line.split("=", 1)
            key = key.strip()
            value = _parse_value(raw_value.strip(), lineno)
            if section in ("exclude", "forbidden"):
                if key not in ("pattern", "reason"):
                    raise PolicyError("line %d: unknown key %s" % (lineno, key))
                current[key] = value
            elif section == "options":
                if key != "include_ounpu_integrations":
                    raise PolicyError("line %d: unknown option %s" % (lineno, key))
                if not isinstance(value, bool):
                    raise PolicyError("line %d: %s must be a boolean" % (lineno, key))
                options[key] = value
            else:
                if key == "version":
                    if not isinstance(value, int):
                        raise PolicyError("line %d: version must be an integer" % lineno)
                    version = value
                else:
                    raise PolicyError("line %d: unknown top-level key %s" % (lineno, key))

    if version != 1:
        raise PolicyError("manifest version must be 1")
    if "include_ounpu_integrations" not in options:
        raise PolicyError("manifest [options] must set include_ounpu_integrations")
    for table_name, entries in (("exclude", excludes), ("forbidden", forbidden)):
        for index, entry in enumerate(entries):
            if not entry.get("pattern") or not isinstance(entry["pattern"], str):
                raise PolicyError("%s entry %d missing pattern" % (table_name, index + 1))
            if not entry.get("reason") or not isinstance(entry["reason"], str):
                raise PolicyError("%s entry %d missing reason" % (table_name, index + 1))

    return {
        "version": version,
        "options": options,
        "excludes": excludes,
        "forbidden": forbidden,
    }


def match_pattern(path: str, pattern: str) -> bool:
    """Match a repo-relative POSIX path against a manifest glob pattern.

    Patterns without a slash match any path component (so `AGENTS.md` and
    `*.local.*` apply at any depth). A trailing slash marks a directory name.
    `dir/**` matches the directory and everything below it.
    """
    while path.startswith("./"):
        path = path[2:]
    path = path.strip("/")
    if not path or not pattern:
        return False
    if pattern.endswith("/"):
        name = pattern.rstrip("/")
        if "/" not in name:
            return any(fnmatch.fnmatchcase(part, name) for part in path.split("/"))
        return path == name or path.startswith(name + "/") or fnmatch.fnmatchcase(
            path, pattern.rstrip("/") + "/*"
        )
    if pattern.startswith("**/"):
        rest = pattern[3:]
        if match_pattern(path, rest):
            return True
        parts = path.split("/")
        for i in range(1, len(parts)):
            if match_pattern("/".join(parts[i:]), rest):
                return True
        return False
    if pattern.endswith("/**"):
        base = pattern[:-3]
        return path == base or path.startswith(base + "/") or (
            "/" not in base
            and any(fnmatch.fnmatchcase(part, base) for part in path.split("/"))
        )
    if "/" in pattern:
        return fnmatch.fnmatchcase(path, pattern)
    return any(fnmatch.fnmatchcase(part, pattern) for part in path.split("/"))


def match_forbidden_path(path: str, policy: dict):
    """Return the first matching forbidden rule for path, or None."""
    for rule in policy["forbidden"]:
        if match_pattern(path, rule["pattern"]):
            return rule
    return None


def contains_private_key(data: bytes) -> bool:
    return PRIVATE_KEY_RE.search(data) is not None
