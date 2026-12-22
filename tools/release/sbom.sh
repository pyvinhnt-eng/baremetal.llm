#!/usr/bin/env bash
# Generate supply-chain inventory for a release:
#   - CycloneDX JSON SBOMs for the root Cargo workspace and platform/android
#   - Gradle releaseRuntimeClasspath dependency report for the Android app
#
# Usage: tools/release/sbom.sh OUTDIR
#
# cargo-cyclonedx writes each SBOM next to the crate's Cargo.toml; this script
# moves all generated files into OUTDIR so the source tree stays clean.
set -euo pipefail

if [ "$#" -ne 1 ]; then
    echo "usage: $0 OUTDIR" >&2
    exit 2
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUTDIR="$1"
mkdir -p "$OUTDIR"
OUTDIR="$(cd "$OUTDIR" && pwd)"

if ! command -v cargo-cyclonedx >/dev/null 2>&1; then
    echo "sbom.sh: cargo-cyclonedx is not installed" >&2
    exit 1
fi

MARKER="$(mktemp)"
trap 'rm -f "$MARKER"' EXIT

# Move every *.cdx.json generated since MARKER into DEST, preserving the path
# relative to the repository root so crate names stay unambiguous.
collect() {
    local dest="$1"
    local generated=()
    while IFS= read -r -d '' file; do
        generated+=("$file")
    done < <(find "$ROOT" \
        \( -path "$ROOT/target" -o -path "$OUTDIR" -o -path "$ROOT/.git" \) -prune -o \
        -name '*.cdx.json' -newer "$MARKER" -print0)

    if [ "${#generated[@]}" -eq 0 ]; then
        echo "sbom.sh: cargo-cyclonedx produced no SBOM files" >&2
        exit 1
    fi

    local file rel target
    for file in "${generated[@]}"; do
        rel="${file#"$ROOT"/}"
        target="$dest/$rel"
        mkdir -p "$(dirname "$target")"
        mv "$file" "$target"
        echo "wrote ${target#"$OUTDIR"/}"
    done
}

echo "==> CycloneDX: root workspace"
touch "$MARKER"
(
    cd "$ROOT"
    cargo cyclonedx --format json --manifest-path "$ROOT/Cargo.toml"
)
collect "$OUTDIR/root"

echo "==> CycloneDX: platform/android"
touch "$MARKER"
(
    cd "$ROOT"
    cargo cyclonedx --format json --manifest-path "$ROOT/platform/android/Cargo.toml"
)
collect "$OUTDIR/android"

echo "==> Gradle: apps/android :app:dependencies releaseRuntimeClasspath"
GRADLE_OUT="$OUTDIR/android-gradle-releaseRuntimeClasspath.txt"
(
    cd "$ROOT/apps/android"
    ./gradlew --no-daemon --console=plain :app:dependencies \
        --configuration releaseRuntimeClasspath
) >"$GRADLE_OUT" 2>&1
echo "wrote ${GRADLE_OUT#"$OUTDIR"/}"

echo "SBOM output in $OUTDIR"
