#!/usr/bin/env bash
# Phase 16 host reliability tests and repeated QEMU smoke boots.
set -uo pipefail

usage() {
    printf 'Usage: %s [--long]\n' "$0"
    printf 'Set RELIABILITY_MODEL_DIR to the directory containing the GGUF fixtures.\n'
}

case "${1:-}" in
    '') export RELIABILITY_LONG=0; boots=3 ;;
    --long) export RELIABILITY_LONG=1; boots=10 ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
esac
if (( $# > 1 )); then
    usage >&2
    exit 2
fi

root=$(cd "$(dirname "$0")/.." && pwd) || exit 1
cd "$root" || exit 1
RELIABILITY_MODEL_DIR="${RELIABILITY_MODEL_DIR:-$root/models}"
if [[ "$RELIABILITY_MODEL_DIR" != /* ]]; then
    RELIABILITY_MODEL_DIR="$root/$RELIABILITY_MODEL_DIR"
fi
export RELIABILITY_MODEL_DIR
smollm=smollm2-135m-instruct-q4_0.gguf
tiny=stories260K-q4_0.gguf

log=$(mktemp "${TMPDIR:-/tmp}/bmllm-validate.XXXXXX") || exit 1
trap 'rm -f "$log"' EXIT
failed=0

run_case() {
    local label="$1"
    shift
    if "$@" >"$log" 2>&1; then
        printf 'PASS  %s\n' "$label"
    else
        printf 'FAIL  %s\n' "$label"
        cat "$log" >&2
        failed=1
    fi
}

rust_tests() {
    local package="$1" target="$2"
    shift 2
    local output
    # The host tests need optimized inference, but fat LTO slows clean builds.
    if ! output=$(CARGO_PROFILE_RELEASE_LTO=off cargo test --release --locked --color never \
        -p "$package" --test "$target" -- --nocapture "$@" 2>&1); then
        printf '%s\n' "$output"
        return 1
    fi
    if ! printf '%s\n' "$output" | grep -E '^test result: ok\. [1-9][0-9]* passed;' >/dev/null ||
        [[ "$output" == *SKIP:* ]]; then
        printf '%s\n' "$output"
        return 1
    fi
}

with_model() {
    local label="$1" model="$2"
    shift 2
    if [[ -f "$RELIABILITY_MODEL_DIR/$model" ]]; then
        run_case "$label" rust_tests reliability "$@"
    else
        printf 'SKIP  %s (missing %s)\n' "$label" "$RELIABILITY_MODEL_DIR/$model"
    fi
}

qemu_boots() {
    local i status=0
    for ((i = 1; i <= boots; i++)); do
        printf 'QEMU smoke boot %d/%d\n' "$i" "$boots"
        tools/qemu-smoke.sh || status=1
    done
    return "$status"
}

cycles=$(( RELIABILITY_LONG == 1 ? 100 : 20 ))
with_model "SmolLM2 Q4_0 lifecycle ($cycles load/drop cycles)" "$smollm" lifecycle
run_case 'Hosted worker pool (1, 2, 4, 8 workers)' rust_tests reliability pool
with_model 'Context exhaustion and session budget' "$smollm" context
with_model 'Session allocator failure and cleanup' "$smollm" alloc_failure
with_model 'Ten-turn conversation reuse and reset parity' "$smollm" conversation --skip cancel
with_model 'Cancellation during prefill and recovery' "$smollm" conversation cancel_during_prefill
with_model 'Cancellation during decode and recovery' "$smollm" conversation cancel_during_decode
run_case 'ThermalGate missing sensor' rust_tests reliability thermal missing_sensor_is_bounded --exact
run_case 'ThermalGate unvalidated sensor appearing mid-run' rust_tests reliability thermal sensor_that_never_validates_then_appears_is_not_trusted_mid_run --exact
with_model 'ThermalGate sensor loss' "$tiny" thermal sensor_lost_mid_run_cancels_inference --exact
with_model 'ThermalGate over-temperature' "$tiny" thermal over_temperature_stops_and_refuses_hot_admission --exact
with_model 'ThermalGate rapid rise' "$tiny" thermal rapid_rise_below_max_stops --exact
with_model 'ThermalGate healthy run and cooldown' "$tiny" thermal healthy_run_completes_and_cooldown_is_enforced --exact
with_model 'Benchmark interruption, incomplete record, and recovery' "$tiny" bench_interrupt
run_case 'USB ACM disconnect and reconnect' rust_tests usb-acm reliability disconnect_and_reconnect_reenumerates_from_clean_control_state --exact
run_case 'USB ACM TX ring full' rust_tests usb-acm reliability tx_full_keeps_the_newest_bytes_in_fifo_order --exact
run_case 'USB ACM RX overflow' rust_tests usb-acm reliability rx_overflow_keeps_unread_bytes_and_accepts_input_after_drain --exact

if [[ -x tools/qemu-smoke.sh ]] && command -v qemu-system-aarch64 >/dev/null; then
    run_case "QEMU repeated boot ($boots smoke boots)" qemu_boots
else
    printf 'SKIP  QEMU repeated boot (missing QEMU or tools/qemu-smoke.sh)\n'
fi

printf 'NEEDS-DEVICE-WINDOW  Repeated phone boot\n'
printf 'NEEDS-DEVICE-WINDOW  USB unplug and reconnect on the phone\n'
printf 'NEEDS-DEVICE-WINDOW  Sustained inference on the phone\n'
exit "$failed"
