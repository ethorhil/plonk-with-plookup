# Testing Tiers

This project now has two compile modes:

- **Default**: lookup-native decode/validation enabled.
- **Fallback**: arithmetic-only decode checks via `--features vm-legacy-no-lookups`.

## Tier 1 — Fast Regression

Run both modes after functional changes:

```bash
cargo test
cargo test --features vm-legacy-no-lookups
```

## Tier 2 — Medium Proving Smoke

Run targeted ignored proving tests in both modes:

```bash
cargo test dsl_smoke_proves_minimal_program -- --ignored
cargo test --features vm-legacy-no-lookups dsl_smoke_proves_minimal_program -- --ignored

cargo test dsl_v2_non_halting_allowed_when_must_halt_false -- --ignored
cargo test --features vm-legacy-no-lookups dsl_v2_non_halting_allowed_when_must_halt_false -- --ignored
```

### Tier 2 Perf Matrix Harness

Use the harness to run a fixed medium-test matrix in both modes and generate machine-readable summaries:

```bash
bash scripts/perf_medium_matrix.sh
```

Optional controls:

- `RUNS` (default `1`) to repeat each mode/test pair and average timings.
- `OUT_DIR` to override the default timestamped output location.

Generated artifacts are written to `coordination/perf/<timestamp>/` (or `OUT_DIR`):

- `raw/`: one log per run/mode/test, including `/usr/bin/time -p` output.
- `summary.csv`: per-test aggregated metrics (`test_name`, `default_seconds`, `fallback_seconds`, `delta_percent`, `status`).
- `summary.md`: readable table plus automatic rollout gate verdict.

Rollout gate check used by `summary.md`:

- No medium test is slower than `+10%` in default mode.
- At least one medium test is `>=5%` faster in default mode.

Optional negative proving smoke:

```bash
cargo test dsl_ram_roundtrip_rejects_wrong_expected_output -- --ignored
cargo test --features vm-legacy-no-lookups dsl_ram_roundtrip_rejects_wrong_expected_output -- --ignored
```

## Tier 3 — Long Proving (Manual / Overnight)

```bash
cargo test dsl_program_proves_and_verifies -- --ignored
cargo test dsl_ram_roundtrip_proves_and_verifies -- --ignored
cargo test zkvm_demo_proves_and_verifies -- --ignored
cargo test zkvm_new_opcodes_program_proves_and_verifies -- --ignored
```

## Runtime Notes (March 3, 2026)

Environment snapshot:

- `Darwin arm64` laptop
- Rust `test` profile

Observed medium proving examples (lookup default vs fallback):

- `dsl_smoke_proves_minimal_program`: `134.45s` vs `116.06s` (`+15.8%` slower in default)
- `dsl_v2_non_halting_allowed_when_must_halt_false`: `125.65s` vs `103.50s` (`+21.4%` slower in default)
- `dsl_v2_halt_minimal_program_proves_and_verifies`: `123.74s` vs `107.96s` (`+14.6%` slower in default)
- `dsl_v2_halting_program_proves_and_verifies` (original longer HALT fixture): exceeded local budget (`>15 min`) before manual stop

Current status versus rollout gate:

- lookup path is stable and passes correctness parity
- performance gate is **not yet met** (`>10%` slowdown in tested medium proving cases)

## Profiling (Optional Branch)

`vm-profile` adds diagnostic timing lines in machine-parseable format:

- `PROFILE|component=<label>|ms=<elapsed>`

No profiling output is emitted unless the feature is enabled.

Quick compile checks:

```bash
cargo test --no-run
cargo test --no-run --features vm-profile
cargo test --no-run --features "vm-legacy-no-lookups vm-profile"
```

Profiled medium compare runner (both lookup default and fallback):

```bash
./scripts/profile_medium_compare.sh
```

Targeted single-test runs:

```bash
cargo test dsl_smoke_proves_minimal_program --features vm-profile -- --ignored --nocapture
cargo test dsl_smoke_proves_minimal_program --features "vm-legacy-no-lookups vm-profile" -- --ignored --nocapture
```

The runner writes logs and a markdown breakdown to:

- `coordination/perf/<timestamp>/logs/*.log`
- `coordination/perf/<timestamp>/profile_breakdown.md`

Caveat: profiling instrumentation adds overhead; use it for phase attribution and hotspot ranking, not absolute benchmark numbers.
