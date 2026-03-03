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

- `dsl_smoke_proves_minimal_program`: `121.37s` vs `103.58s` (`+17.2%` slower in default)
- `dsl_v2_non_halting_allowed_when_must_halt_false`: `120.63s` vs `101.02s` (`+19.4%` slower in default)
- `dsl_v2_halt_minimal_program_proves_and_verifies`: `116.57s` vs `97.24s` (`+19.9%` slower in default)
- `dsl_v2_halting_program_proves_and_verifies` (original longer HALT fixture): exceeded local budget (`>15 min`) before manual stop

Current status versus rollout gate:

- lookup path is stable and passes correctness parity
- performance gate is **not yet met** (`>10%` slowdown in tested medium proving cases)
