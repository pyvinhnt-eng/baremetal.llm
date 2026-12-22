#!/usr/bin/env python3
"""Check release workflow secret policy.

Every job in .github/workflows/release.yml that references a
`secrets.BMLLM_RELEASE_*` secret must declare an `environment:` key so the
job is gated by a protected deployment environment.

Prints a short detail line on success or failure; exits 0 on success, 1 on
policy violation, 2 on a missing/unreadable workflow.
"""
import os
import re
import sys


def main(argv):
    root = argv[1] if len(argv) > 1 else os.path.abspath(
        os.path.join(os.path.dirname(__file__), "..", "..")
    )
    path = os.path.join(root, ".github", "workflows", "release.yml")
    try:
        with open(path, encoding="utf-8") as fh:
            lines = fh.read().splitlines()
    except OSError as exc:
        print("cannot read %s: %s" % (path, exc), file=sys.stderr)
        return 2

    jobs = {}
    current = None
    in_jobs = False
    for raw in lines:
        if raw.lstrip().startswith("#"):
            continue
        code = raw.split("#", 1)[0].rstrip()
        if not code.strip():
            continue
        if re.match(r"^jobs:\s*$", code):
            in_jobs = True
            current = None
            continue
        if not in_jobs:
            continue
        if not code.startswith(" "):
            in_jobs = False
            current = None
            continue
        header = re.match(r"^  ([A-Za-z0-9_-]+):\s*$", code)
        if header:
            current = header.group(1)
            jobs[current] = {"environment": None, "secrets": []}
            continue
        if current is None:
            continue
        env_match = re.match(r"^    environment:\s*(.*)$", code)
        if env_match:
            value = env_match.group(1).split("#", 1)[0].strip()
            # A null or empty environment gates nothing (review Lh-6).
            if value.strip("'\"").lower() in ("null", "~"):
                value = ""
            elif value in ('""', "''"):
                value = ""
            elif value == "":
                value = "<block>"
            jobs[current]["environment"] = value
        if "secrets.BMLLM_RELEASE_" in code:
            jobs[current]["secrets"].append(code.strip())

    secret_jobs = {name: info for name, info in jobs.items() if info["secrets"]}
    unprotected = [name for name, info in secret_jobs.items() if not info["environment"]]
    if not secret_jobs:
        print("no job references secrets.BMLLM_RELEASE_")
        return 1
    if unprotected:
        print(
            "job %s uses secrets.BMLLM_RELEASE_* without an environment: key"
            % unprotected[0]
        )
        return 1
    print(
        ", ".join(
            "%s -> environment %s" % (name, info["environment"])
            for name, info in sorted(secret_jobs.items())
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
