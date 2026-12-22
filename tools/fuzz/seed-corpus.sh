#!/usr/bin/env bash
# Build seed corpora for the cargo-fuzz targets in fuzz/ (git-ignored output).
#
# Usage: tools/fuzz/seed-corpus.sh [CORPUS_DIR]   (default: fuzz/corpus)
#
# Seeds are generated, never committed: GGUF seeds come from the small
# stories260K test models fetched by tools/models (weights stay out of git),
# GPT from tools/fuzz/make-gpt-seed.py, FAT32/exFAT from tools/mkdisk. Missing
# sources are reported as SKIP and the target starts from an empty corpus.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
OUT=${1:-$ROOT/fuzz/corpus}
MODELS=$ROOT/tools/models/.cache/models
mkdir -p "$OUT"/{gguf_parse,gguf_split,model_admission,bench_record,gpt_parse,fat32_mount,exfat_mount,tokenizer_encode}

found=0
for m in stories260K-f32 stories260K-q8_0 stories260K-q4_0; do
  if [[ -f $MODELS/$m.gguf ]]; then
    cp "$MODELS/$m.gguf" "$OUT/gguf_parse/$m.gguf"
    # gguf_split: leading shard-count byte (0 = one shard), then the shard.
    { printf '\x00'; cat "$MODELS/$m.gguf"; } >"$OUT/gguf_split/$m.gguf"
    # model_admission: 20 config bytes (context 256, reserve, prefill batch
    # 16, budget 1 GiB, little-endian u32 words), then the GGUF.
    { printf '\x00\x01\x00\x00\x00\x10\x00\x00\x10\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x40'
      cat "$MODELS/$m.gguf"; } >"$OUT/model_admission/$m.gguf"
    found=1
  fi
done
[[ $found == 1 ]] || echo "SKIP gguf seeds: run tools/models first ($MODELS missing)"

python3 "$ROOT/tools/fuzz/make-gpt-seed.py" "$OUT/gpt_parse/basic.img"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
printf 'hello baremetal\n' >"$tmp/hello.txt"
(cd "$ROOT" && cargo run -q -p mkdisk -- "$tmp/fat32.img" --fs fat32 --size-mib 34 \
  --add "$tmp/hello.txt" docs/hello.txt)
(cd "$ROOT" && cargo run -q -p mkdisk -- "$tmp/exfat.img" --fs exfat --size-mib 8 \
  --add "$tmp/hello.txt" docs/hello.txt)
# The mount targets pad inputs, so a 1 MiB prefix holds all metadata.
head -c 1048576 "$tmp/fat32.img" >"$OUT/fat32_mount/basic.img"
head -c 1048576 "$tmp/exfat.img" >"$OUT/exfat_mount/basic.img"

# bench_record: real benchmark records from the repository (JSON text).
n=0
while IFS= read -r f; do
  cp "$ROOT/$f" "$OUT/bench_record/$n.json"; n=$((n + 1))
  [[ $n -ge 16 ]] && break
done < <(cd "$ROOT" && git ls-files 'benchmarks/results/*/records/*.json')
[[ $n -gt 0 ]] || echo "SKIP bench_record seeds: no tracked records"

printf 'Once upon a time' >"$OUT/tokenizer_encode/plain.txt"
printf 'h\xc3\xa9llo \xe4\xb8\x96\xe7\x95\x8c \xf0\x9f\x98\x80' >"$OUT/tokenizer_encode/utf8.txt"
printf '<s></s><unk>  \t\n' >"$OUT/tokenizer_encode/special.txt"
echo "seed corpora in $OUT"
