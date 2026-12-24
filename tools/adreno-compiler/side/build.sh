#!/bin/sh
# The second half of the build, after ../build.sh: a compiler that obeys the
# dp2acc source parity rule (dp2acc-parity.patch), which rebuilds the packages
# holding dp2acc under their own names, and Mesa's ir3 assembler behind ir3-asm
# for the marker probe. It is kept out of patches/ and compiler/ so that the
# compiler revision, and so the bytes, of every other package hold.
#   BUILD_DIR, PYTHON, JOBS as in ../build.sh; OUT_DIR default ../artifacts
set -eu
here=$(cd "$(dirname "$0")" && pwd)
BUILD_DIR=$(cd "${BUILD_DIR:-$here/../../../target/adreno}" && pwd)
OUT_DIR=$(cd "${OUT_DIR:-$here/../artifacts}" && pwd)
export BUILD_DIR
PATH="$BUILD_DIR/venv/bin:$BUILD_DIR/prefix/bin:$PATH"
dir=$BUILD_DIR/mesa-src/mesa-26.3.3/src/freedreno/offline
mesa=$BUILD_DIR/mesa-src/mesa-26.3.3
# ../build.sh unpacks Mesa fresh; a second run of this script finds it applied.
patch -s -R -f --dry-run -p1 -d "$mesa" <"$here/dp2acc-parity.patch" >/dev/null 2>&1 ||
    patch -s -p1 -d "$mesa" <"$here/dp2acc-parity.patch"
cp "$here/ir3_asm.c" "$dir/"
cp "$here/../compiler/meson.build" "$dir/"
cat "$here/meson.build.add" >>"$dir/meson.build"
ninja -C "$BUILD_DIR/mesa-build" -j"${JOBS:-4}" src/freedreno/offline/ir3-asm \
    src/freedreno/offline/adreno-offline src/freedreno/isa/ir3-disasm \
    >"$BUILD_DIR/ninja-side.log" 2>&1 || { tail -40 "$BUILD_DIR/ninja-side.log" >&2; exit 1; }
"${PYTHON:-python3}" -I "$here/pack_side.py" "$here/.." "$BUILD_DIR" "$OUT_DIR"
