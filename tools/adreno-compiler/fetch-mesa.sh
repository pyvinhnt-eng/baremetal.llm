#!/bin/sh
# Downloads and unpacks the pinned sources and tools into $BUILD_DIR.
# Nothing is installed system-wide. Every download is checked by SHA-256.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
BUILD_DIR=${BUILD_DIR:-$here/../../target/adreno}
mkdir -p "$BUILD_DIR"
BUILD_DIR=$(cd "$BUILD_DIR" && pwd)
dl=${DL_DIR:-$BUILD_DIR/dl}
mkdir -p "$dl"

fetch() { # url file sha256
    [ -f "$dl/$2" ] || curl -fsSL -o "$dl/$2" "$1"
    echo "$3  $dl/$2" | shasum -a 256 -c - >/dev/null || { echo "checksum mismatch: $2" >&2; exit 1; }
}
fetch https://archive.mesa3d.org/mesa-26.3.3.tar.xz mesa-26.3.3.tar.xz \
    36d5dd6f96244ceb3ab27e93cd20da63c8c57800151d032955d4d7adc81df025
fetch https://ftp.gnu.org/gnu/bison/bison-3.8.2.tar.xz bison-3.8.2.tar.xz \
    9bba0214ccf7f1079c5d59210045227bcf619519840ebfa80cd3849cff5a5bf2
# glslang tag 16.7.0, commit d1af4663be4afac702c852479b233a93272165b9
fetch https://github.com/KhronosGroup/glslang/archive/refs/tags/16.7.0.tar.gz glslang-16.7.0.tar.gz \
    68b6beb0d4575fdac61b0530a46a427993543124f751fd08954048b4bf6ec04e

# Mesa is unpacked fresh each time so the patches always apply to pristine files.
rm -rf "$BUILD_DIR/mesa-src"
mkdir -p "$BUILD_DIR/mesa-src"
tar -xf "$dl/mesa-26.3.3.tar.xz" -C "$BUILD_DIR/mesa-src"
for p in "$here"/patches/*.patch; do
    patch -s -p1 -d "$BUILD_DIR/mesa-src/mesa-26.3.3" <"$p"
done
