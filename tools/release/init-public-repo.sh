#!/usr/bin/env bash
# Initialise a single-commit public git repository inside an export directory.
# Usage: PUBLIC_GIT_NAME=... PUBLIC_GIT_EMAIL=... tools/release/init-public-repo.sh <dir>
#
# The commit identity is supplied only for that commit via `git -c` (never in
# global or repository config). Dates come from the source commit recorded in
# EXPORT-SOURCE.txt. No remote is ever added.
set -euo pipefail

if [ "$#" -ne 1 ]; then
    echo "usage: $0 <dir>" >&2
    exit 2
fi

DIR="$1"
if [ ! -d "$DIR" ]; then
    echo "init-public-repo: not a directory: $DIR" >&2
    exit 2
fi
DIR="$(cd "$DIR" && pwd -P)"

if [ ! -f "$DIR/EXPORT-MANIFEST.txt" ] || [ ! -f "$DIR/EXPORT-SOURCE.txt" ]; then
    echo "init-public-repo: not an export directory (missing export metadata): $DIR" >&2
    exit 2
fi

cd "$DIR"

if [ ! -d .git ]; then
    git init -q
fi

if git rev-parse --verify -q HEAD >/dev/null 2>&1; then
    echo "init-public-repo: repository already has a commit; refusing to add another" >&2
    exit 1
fi

# Force-add: the directory holds exactly the exported files, and a file the
# source tracked can still match the snapshot's own .gitignore (La-4).
git add -A -f
staged="$(git ls-files | wc -l | tr -d ' ')"
on_disk="$(find . -path ./.git -prune -o \( -type f -o -type l \) -print | wc -l | tr -d ' ')"
if [ "$staged" != "$on_disk" ]; then
    echo "init-public-repo: staged $staged files but the export has $on_disk; refusing" >&2
    exit 1
fi

if [ -z "${PUBLIC_GIT_NAME:-}" ] || [ -z "${PUBLIC_GIT_EMAIL:-}" ]; then
    echo "BLOCKED: public identity not configured"
    exit 2
fi

SOURCE_SHA="$(sed -n 's/^source_commit=//p' EXPORT-SOURCE.txt | head -n 1)"
SOURCE_DATE="$(sed -n 's/^source_commit_date=//p' EXPORT-SOURCE.txt | head -n 1)"
if [[ ! "$SOURCE_SHA" =~ ^[0-9a-f]{40}$ ]]; then
    echo "init-public-repo: EXPORT-SOURCE.txt has no valid source_commit" >&2
    exit 1
fi
if [ -z "$SOURCE_DATE" ]; then
    SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    SOURCE_DATE="$(TZ=UTC git -C "$SCRIPT_DIR/../.." show -s --date=format-local:%Y-%m-%dT%H:%M:%SZ --format=%cd "$SOURCE_SHA" 2>/dev/null || true)"
fi
if [ -z "$SOURCE_DATE" ]; then
    echo "init-public-repo: cannot determine source commit date" >&2
    exit 1
fi

GIT_AUTHOR_DATE="$SOURCE_DATE" GIT_COMMITTER_DATE="$SOURCE_DATE" \
    git -c user.name="$PUBLIC_GIT_NAME" -c user.email="$PUBLIC_GIT_EMAIL" \
        commit -q -m "Public snapshot of baremetal.llm source commit $SOURCE_SHA"

echo "init-public-repo: created initial commit $(git rev-parse HEAD) from source $SOURCE_SHA"
