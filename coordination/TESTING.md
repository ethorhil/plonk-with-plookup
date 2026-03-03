# Testing Tiers

This project uses three practical test tiers so local iteration stays fast while still enabling full proving validation.

## Tier 1 — Fast Regression

Run on every edit:

```bash
cargo test
```

This covers parser/build/shape/sanity tests and excludes expensive ignored proving tests.

## Tier 2 — Medium Proving Smoke

Run when touching proving/circuit internals:

```bash
cargo test dsl_smoke_proves_minimal_program -- --ignored
cargo test dsl_ram_roundtrip_rejects_wrong_expected_output -- --ignored
```

These are small, targeted proving checks that usually finish in reasonable time on local hardware.

## Tier 3 — Long Proving (Manual / Overnight)

Run for deeper confidence before major merges:

```bash
cargo test dsl_program_proves_and_verifies -- --ignored
cargo test dsl_ram_roundtrip_proves_and_verifies -- --ignored
cargo test zkvm_demo_proves_and_verifies -- --ignored
cargo test zkvm_new_opcodes_program_proves_and_verifies -- --ignored
```

These tests can run for multiple minutes (or longer) depending on machine load and backend cost.

## Runtime Notes (observed)

Environment snapshot:

- `Darwin ... arm64` (`uname -a`)
- Rust `test` profile, local laptop run

Observed examples:

- `dsl_smoke_proves_minimal_program`: 104.49s
- `dsl_ram_roundtrip_rejects_wrong_expected_output`: 0.02s
- `dsl_program_proves_and_verifies`: exceeded local budget (>10 minutes observed) before manual stop
- `zkvm_new_opcodes_program_proves_and_verifies`: exceeded local budget (>8 minutes observed) before manual stop

Use Tier 3 selectively during normal development.
