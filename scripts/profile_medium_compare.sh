#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CARGO_BIN="${CARGO_BIN:-/Users/thore-work/.cargo/bin/cargo}"

if [ "$#" -gt 0 ]; then
  TESTS=("$@")
else
  TESTS=(
    "dsl_smoke_proves_minimal_program"
    "dsl_v2_halt_minimal_program_proves_and_verifies"
  )
fi

TIMESTAMP="$(date -u +"%Y%m%d-%H%M%S")"
OUT_DIR="${ROOT_DIR}/coordination/perf/${TIMESTAMP}"
LOG_DIR="${OUT_DIR}/logs"
mkdir -p "${LOG_DIR}"

MODE_LOG_ARGS=()

run_mode() {
  local mode="$1"
  local features="$2"

  for test_name in "${TESTS[@]}"; do
    local log_path="${LOG_DIR}/${mode}-${test_name}.log"
    echo "Running ${mode}: ${test_name}"
    "${CARGO_BIN}" test "${test_name}" --features "${features}" -- --ignored --nocapture >"${log_path}" 2>&1
    MODE_LOG_ARGS+=("${mode}=${log_path}")
  done
}

run_mode "default" "vm-profile"
run_mode "fallback" "vm-legacy-no-lookups vm-profile"

REPORT_PATH="$(
  python3 "${ROOT_DIR}/scripts/profile_report.py" \
    --out-dir "${OUT_DIR}" \
    "${MODE_LOG_ARGS[@]}"
)"

echo "Logs: ${LOG_DIR}"
echo "Report: ${REPORT_PATH}"
