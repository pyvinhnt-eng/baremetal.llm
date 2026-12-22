#!/usr/bin/env bash
# Run a bounded, resumable cargo-fuzz campaign and write one summary row per target.
#
# Usage: tools/fuzz/campaign.sh STAGE SECONDS [JOBS] [TARGET...]
#   STAGE    label for this campaign (e.g. smoke, extended, overnight)
#   SECONDS  -max_total_time for each target
#   JOBS     targets run at the same time (default 2)
#   TARGET   targets to run (default: every fuzz/fuzz_targets/*.rs)
#
# Bounds: -rss_limit_mb=2048 and -malloc_limit_mb=2048 per process, -timeout=10 s
# per input, -max_len=2 MiB, `nice -n 10`. Output goes to fuzz/campaigns/STAGE/
# (git-ignored): TARGET.log, TARGET.time (peak RSS from /usr/bin/time -l) and
# summary.tsv. libFuzzer writes its stats to stderr, so TARGET.time holds them too. A target whose TARGET.done exists is skipped, so rerunning the
# same command resumes an interrupted campaign. Corpora persist in fuzz/corpus/
# and crashes land in fuzz/artifacts/TARGET/.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
STAGE=${1:?stage}
SECS=${2:?seconds}
JOBS=${3:-2}
shift 3 || shift $#
cd "$ROOT/fuzz"
if [[ $# -gt 0 ]]; then
  TARGETS=("$@")
else
  TARGETS=()
  for f in fuzz_targets/*.rs; do TARGETS+=("$(basename "$f" .rs)"); done
fi
OUT=$ROOT/fuzz/campaigns/$STAGE
mkdir -p "$OUT"
cargo +nightly fuzz build >/dev/null

count_files() { find "$1" -type f 2>/dev/null | wc -l | tr -d ' '; }

run_one() {
  local t=$1
  [[ -f $OUT/$t.done ]] && { echo "skip $t (done)"; return 0; }
  mkdir -p "corpus/$t" "artifacts/$t"
  local before; before=$(count_files "corpus/$t")
  local start; start=$(date -u +%Y-%m-%dT%H:%M:%SZ)
  local rc=0
  /usr/bin/time -l nice -n 10 cargo +nightly fuzz run "$t" "corpus/$t" -- \
    -max_total_time="$SECS" -rss_limit_mb=2048 -malloc_limit_mb=2048 \
    -timeout=10 -max_len=2097152 -print_final_stats=1 \
    >"$OUT/$t.log" 2>"$OUT/$t.time" || rc=$?
  local end; end=$(date -u +%Y-%m-%dT%H:%M:%SZ)
  local after; after=$(count_files "corpus/$t")
  local execs; execs=$(grep -Eo 'stat::number_of_executed_units: *[0-9]+' "$OUT/$t.log" "$OUT/$t.time" | grep -Eo '[0-9]+$' | tail -1 || true)
  local cov; cov=$(grep -Eo '#[0-9]+[[:space:]]+(DONE|pulse|NEW|REDUCE)[[:space:]]+cov: [0-9]+ ft: [0-9]+' "$OUT/$t.log" "$OUT/$t.time" | tail -1 | grep -Eo 'cov: [0-9]+ ft: [0-9]+' || true)
  local rss; rss=$(grep -Eo '[0-9]+ +maximum resident set size' "$OUT/$t.time" | grep -Eo '^[0-9]+' | sort -n | tail -1 || true)
  local crashes; crashes=$(count_files "artifacts/$t")
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$t" "$start" "$end" "$SECS" \
    "${execs:-?}" "${cov:-?}" "$(( ${rss:-0} / 1048576 ))MiB" "$before->$after" "$crashes" "$rc" \
    >>"$OUT/summary.tsv"
  [[ $rc == 0 ]] && touch "$OUT/$t.done"
  echo "$t rc=$rc execs=${execs:-?} crashes=$crashes"
}

[[ -f $OUT/summary.tsv ]] || printf 'target\tstart\tend\tseconds\texecs\tcoverage\tpeak_rss\tcorpus\tartifacts\trc\n' >"$OUT/summary.tsv"
pids=()
for t in "${TARGETS[@]}"; do
  run_one "$t" &
  pids+=($!)
  while [[ $(jobs -rp | wc -l) -ge $JOBS ]]; do sleep 5; done
done
wait
cat "$OUT/summary.tsv"
