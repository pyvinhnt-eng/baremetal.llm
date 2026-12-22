#!/usr/bin/env bash
# Create a disposable FAT32 raw disk image and copy host files into it.
# Usage: tools/mkdisk.sh <image.raw> [--size-mib N]
#                        [--add <host-file> <guest-path>]...
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
exec cargo run --quiet -p mkdisk -- "$@"
