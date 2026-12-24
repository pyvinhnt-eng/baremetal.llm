#!/bin/sh
# Builds the offline compiler and regenerates artifacts/ from examples/.
#   BUILD_DIR=dir  build tree (default <repo>/target/adreno)
#   OUT_DIR=dir    output (default tools/adreno-compiler/artifacts)
#   PYTHON=exe     Python >= 3.10 (default python3)
#   JOBS=n         parallel jobs (default 4)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
BUILD_DIR=${BUILD_DIR:-$here/../../target/adreno}
OUT_DIR=${OUT_DIR:-$here/artifacts}
JOBS=${JOBS:-4}
PYTHON=${PYTHON:-python3}
mkdir -p "$BUILD_DIR" "$OUT_DIR"
BUILD_DIR=$(cd "$BUILD_DIR" && pwd)
OUT_DIR=$(cd "$OUT_DIR" && pwd)
export BUILD_DIR

# Mesa reads debug and override variables from the environment.
for v in $(env | sed -n 's/^\(\(IR3\|FD\|MESA\|NIR\|TU\)_[A-Z0-9_]*\)=.*/\1/p'); do unset "$v"; done

"$PYTHON" -c 'import sys; sys.exit(sys.version_info < (3, 10))' ||
    { echo "need Python >= 3.10; set PYTHON=" >&2; exit 1; }
[ -x "$BUILD_DIR/venv/bin/meson" ] || {
    "$PYTHON" -m venv "$BUILD_DIR/venv"
    "$BUILD_DIR/venv/bin/pip" install -q --require-hashes -r "$here/requirements.txt"
}
PATH="$BUILD_DIR/venv/bin:$BUILD_DIR/prefix/bin:$PATH"

"$here/fetch-mesa.sh"
dl=${DL_DIR:-$BUILD_DIR/dl}

[ -x "$BUILD_DIR/prefix/bin/bison" ] || (
    mkdir -p "$BUILD_DIR/bison-src"
    tar -xf "$dl/bison-3.8.2.tar.xz" -C "$BUILD_DIR/bison-src"
    cd "$BUILD_DIR/bison-src/bison-3.8.2"
    { ./configure --prefix="$BUILD_DIR/prefix" && make -j"$JOBS" && make install; } >"$BUILD_DIR/bison.log" 2>&1
)
[ -x "$BUILD_DIR/prefix/bin/glslang" ] || {
    mkdir -p "$BUILD_DIR/glslang-src"
    tar -xf "$dl/glslang-16.7.0.tar.gz" -C "$BUILD_DIR/glslang-src"
    {
        cmake -S "$BUILD_DIR/glslang-src/glslang-16.7.0" -B "$BUILD_DIR/glslang-build" \
            -DCMAKE_BUILD_TYPE=Release -DENABLE_OPT=OFF -DGLSLANG_TESTS=OFF \
            -DCMAKE_INSTALL_PREFIX="$BUILD_DIR/prefix" &&
            cmake --build "$BUILD_DIR/glslang-build" -j"$JOBS" &&
            cmake --install "$BUILD_DIR/glslang-build"
    } >"$BUILD_DIR/glslang.log" 2>&1
}

mesa=$BUILD_DIR/mesa-src/mesa-26.3.3
mkdir -p "$mesa/src/freedreno/offline"
cp "$here"/compiler/* "$mesa/src/freedreno/offline/"
rm -rf "$BUILD_DIR/mesa-build"
meson setup "$BUILD_DIR/mesa-build" "$mesa" --wrap-mode=nofallback -Dbuildtype=release \
    -Dtools=freedreno -Dgallium-drivers= -Dvulkan-drivers= -Dplatforms= -Dvideo-codecs= \
    -Dopengl=false -Dgbm=disabled -Degl=disabled -Dglx=disabled -Dglvnd=disabled \
    -Dllvm=disabled -Dzstd=disabled -Dzlib=disabled -Dshader-cache=disabled -Dexpat=disabled \
    -Dlibunwind=disabled -Dvalgrind=disabled -Dxmlconfig=disabled -Dlmsensors=disabled \
    >"$BUILD_DIR/meson.log" 2>&1 || { tail -30 "$BUILD_DIR/meson.log" >&2; exit 1; }
ninja -C "$BUILD_DIR/mesa-build" -j"$JOBS" src/freedreno/offline/adreno-offline \
    src/freedreno/isa/ir3-disasm >"$BUILD_DIR/ninja.log" 2>&1 ||
    { tail -40 "$BUILD_DIR/ninja.log" >&2; exit 1; }

"$PYTHON" -I "$here/pack.py" build "$here" "$BUILD_DIR" "$OUT_DIR"
