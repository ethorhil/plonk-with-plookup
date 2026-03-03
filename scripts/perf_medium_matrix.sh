#!/usr/bin/env bash
set -euo pipefail

RUNS="${RUNS:-1}"
if [[ ! "${RUNS}" =~ ^[1-9][0-9]*$ ]]; then
  echo "RUNS must be a positive integer. Got: ${RUNS}" >&2
  exit 2
fi

if command -v cargo >/dev/null 2>&1; then
  CARGO_BIN="$(command -v cargo)"
elif [[ -x "/Users/thore-work/.cargo/bin/cargo" ]]; then
  CARGO_BIN="/Users/thore-work/.cargo/bin/cargo"
else
  echo "cargo not found on PATH and fallback /Users/thore-work/.cargo/bin/cargo is unavailable." >&2
  exit 2
fi

TESTS=(
  "dsl_smoke_proves_minimal_program"
  "dsl_v2_non_halting_allowed_when_must_halt_false"
  "dsl_v2_halt_minimal_program_proves_and_verifies"
)

timestamp="$(date +"%Y%m%d_%H%M%S")"
out_root_default="coordination/perf/${timestamp}"
out_root="${OUT_DIR:-${out_root_default}}"
raw_dir="${out_root}/raw"
summary_csv="${out_root}/summary.csv"
summary_md="${out_root}/summary.md"

mkdir -p "${raw_dir}"

run_one() {
  local mode="$1"
  local test_name="$2"
  local run_idx="$3"
  local log_file="${raw_dir}/${test_name}__${mode}__run${run_idx}.log"
  local -a cmd

  if [[ "${mode}" == "default" ]]; then
    cmd=("${CARGO_BIN}" test "${test_name}" -- --ignored)
  elif [[ "${mode}" == "fallback" ]]; then
    cmd=("${CARGO_BIN}" test --features vm-legacy-no-lookups "${test_name}" -- --ignored)
  else
    echo "Unknown mode: ${mode}" >&2
    return 1
  fi

  echo ">>> [${run_idx}/${RUNS}] ${mode} ${test_name}"
  if ! /usr/bin/time -p "${cmd[@]}" >"${log_file}" 2>&1; then
    echo "FAILED: ${mode} ${test_name} run ${run_idx}" >&2
    echo "See log: ${log_file}" >&2
    return 1
  fi
}

for ((run_idx = 1; run_idx <= RUNS; run_idx++)); do
  for test_name in "${TESTS[@]}"; do
    run_one "default" "${test_name}" "${run_idx}"
    run_one "fallback" "${test_name}" "${run_idx}"
  done
done

python3 scripts/perf_parse.py \
  --raw-dir "${raw_dir}" \
  --summary-csv "${summary_csv}" \
  --summary-md "${summary_md}" \
  --runs "${RUNS}" \
  --test "${TESTS[0]}" \
  --test "${TESTS[1]}" \
  --test "${TESTS[2]}"

summary_md_abs="$(cd "$(dirname "${summary_md}")" && pwd)/$(basename "${summary_md}")"
echo "Summary markdown: ${summary_md_abs}"
