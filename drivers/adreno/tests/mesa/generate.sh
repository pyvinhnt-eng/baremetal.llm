#!/bin/sh
# Regenerate expected_words.rs from a Mesa checkout at the pinned commit.
# Usage: drivers/adreno/tests/mesa/generate.sh <mesa checkout>
set -eu
mesa=$1
pin=fec8830e9c94b1d67f3d8469467d5529fb2978cd
got=$(git -C "$mesa" rev-parse HEAD)
[ "$got" = "$pin" ] || { echo "Mesa is at $got, expected $pin" >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
out="$here/../../../../target/adreno-mesa"
mkdir -p "$out"
reg="$mesa/src/freedreno/registers"
for f in a6xx a6xx_enums a6xx_descriptors a7xx_enums a8xx_enums adreno_pm4 adreno_common; do
    python3 -I "$reg/gen_header.py" --rnn "$reg" --xml "$reg/adreno/$f.xml" c-defines >"$out/$f.xml.h"
done
cc -std=gnu11 -Wall -Wno-#pragma-messages -I "$out" -I "$mesa/src/freedreno/common" "$here/expected.c" -o "$out/expected"
"$out/expected" >"$here/expected_words.rs"
