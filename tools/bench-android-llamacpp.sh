#!/usr/bin/env bash
# Android llama.cpp CPU runner (PENDING device window). Never writes to the
# device; requires adapter binary + model already provisioned on the device.
# Use --dry-run offline to print the exact adb shell commands.
set -euo pipefail
exec "$(cd "$(dirname "$0")" && pwd)/bench-harness.sh" android-llamacpp "$@"
