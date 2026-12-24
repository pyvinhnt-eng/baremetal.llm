#!/bin/sh
# Two builds from empty directories; packages and listings must be identical to
# each other and to the committed artifacts. Downloads are shared and checked.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
root=$here/../../target/adreno-repro
rm -rf "$root"
mkdir -p "$root/dl"
for n in a b; do
    # DL_DIR may name an existing download cache; every file is hash-checked.
    DL_DIR=${DL_DIR:-$root/dl} BUILD_DIR=$root/$n/build OUT_DIR=$root/$n/out "$here/build.sh" >/dev/null
    BUILD_DIR=$root/$n/build OUT_DIR=$root/$n/out "$here/side/build.sh" >/dev/null
    echo "clean build $n done"
done
diff -r "$root/a/out" "$root/b/out"
diff -r "$root/a/out" "$here/artifacts"
echo "reproducible: two clean builds and the committed artifacts are byte-identical"
