# Profiling Breakdown

- Generated (UTC): 2026-03-03 18:23:59

## Inputs

- `default`: `/Users/thore-work/Desktop/codex-projects/zk_vm_th/coordination/perf/20260303-182154-vmprofile-single/logs/default-dsl_smoke_proves_minimal_program.log`

## Hotspots By Mode

### default

| Rank | Component | Total ms | Share | Samples | Avg ms |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 | `prove_and_verify.total` | 123614.018 | 27.66% | 1 | 123614.018 |
| 2 | `zkvm.prover.total` | 106051.914 | 23.73% | 1 | 106051.914 |
| 3 | `prover.total` | 106051.844 | 23.73% | 1 | 106051.844 |
| 4 | `prover.quotient` | 51048.848 | 11.42% | 1 | 51048.848 |
| 5 | `zkvm.setup.process` | 17408.759 | 3.90% | 1 | 17408.759 |
| 6 | `setup.process` | 17408.740 | 3.90% | 1 | 17408.740 |
| 7 | `setup.verifier_prep` | 15949.657 | 3.57% | 1 | 15949.657 |
| 8 | `prover.lookup_terms` | 4481.496 | 1.00% | 1 | 4481.496 |
| 9 | `prover.openings` | 3105.765 | 0.69% | 1 | 3105.765 |
| 10 | `setup.trusted_setup` | 1428.289 | 0.32% | 1 | 1428.289 |
| 11 | `zkvm.verifier.core` | 153.251 | 0.03% | 1 | 153.251 |
| 12 | `verifier.core` | 153.232 | 0.03% | 1 | 153.232 |
| 13 | `setup.permutation_precomp` | 17.137 | 0.00% | 1 | 17.137 |
| 14 | `setup.gate_polys` | 8.293 | 0.00% | 1 | 8.293 |
| 15 | `build.instance.legacy` | 6.675 | 0.00% | 1 | 6.675 |
| 16 | `build.compile` | 6.578 | 0.00% | 1 | 6.578 |
| 17 | `build.synthesize_constraints` | 4.858 | 0.00% | 1 | 4.858 |
| 18 | `setup.lookup_table_polys` | 4.475 | 0.00% | 1 | 4.475 |
| 19 | `build.populate_lookup_table` | 0.202 | 0.00% | 1 | 0.202 |
| 20 | `build.execute_trace` | 0.024 | 0.00% | 1 | 0.024 |
