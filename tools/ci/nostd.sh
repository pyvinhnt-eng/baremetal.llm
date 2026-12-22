#!/usr/bin/env bash
# Shared aarch64-unknown-none no_std / kernel / platform checks.
# tools/verify.sh and .github/workflows/ci.yml both call this so local
# verification and CI use one definition (Phase 20 H1).
# usage: tools/ci/nostd.sh <stage>|all
set -uo pipefail
cd "$(dirname "$0")/../.."
ROOT=$PWD

run_stage() {
  case "$1" in
    no-std-core)
      cargo build --release --target aarch64-unknown-none \
        -p inference-core -p tui -p benchmark -p backend-aarch64 -p usb-acm -p paged-weights -p exec-graph
      ;;
    qcom-ipc)
      # Research workspace kept out of the public snapshot (F23-LIC-1).
      if [ ! -f "$ROOT/crates/qcom-ipc/Cargo.toml" ]; then
        echo "NOT APPLICABLE: crates/qcom-ipc is not in this tree"
        return 0
      fi
      (cd "$ROOT/crates/qcom-ipc" && cargo fmt -- --check \
        && cargo clippy --all-targets -- -D warnings && cargo test --quiet \
        && cargo build --release --target aarch64-unknown-none)
      ;;
    kernel-clippy)
      (cd "$ROOT/kernel" && cargo clippy --release -- -D warnings)
      ;;
    qemu-virt-clippy)
      (cd "$ROOT/platform/qemu-virt" && cargo clippy --target aarch64-unknown-none -- -D warnings)
      ;;
    alioth-clippy-build)
      (cd "$ROOT/platform/alioth" && cargo clippy --target aarch64-unknown-none -- -D warnings && cargo build --release --target aarch64-unknown-none)
      ;;
    alioth-kernel-clippy)
      (cd "$ROOT/kernel" && BMLLM_MODEL_PATH="$ROOT/models/smollm2-135m-instruct-q4_0.gguf" cargo clippy --release --features alioth -- -D warnings)
      ;;
    kernel-build)
      (cd "$ROOT/kernel" && cargo build --release)
      ;;
    *)
      echo "tools/ci/nostd.sh: unknown stage: $1" >&2
      return 2
      ;;
  esac
}

if [ "${1:-}" = "all" ]; then
  fail=0
  for stage_name in no-std-core qcom-ipc kernel-clippy qemu-virt-clippy alioth-clippy-build alioth-kernel-clippy kernel-build; do
    if run_stage "$stage_name"; then
      echo "PASS  nostd/$stage_name"
    else
      echo "FAIL  nostd/$stage_name"
      fail=1
    fi
  done
  exit "$fail"
fi
run_stage "${1:?usage: tools/ci/nostd.sh <stage>|all}"
