# Medium Perf Matrix Summary

- Generated: `2026-03-03 17:09:00 UTC`
- Runs per mode/test: `1`

| test_name | default_seconds | fallback_seconds | delta_percent | status |
| --- | ---: | ---: | ---: | --- |
| `dsl_smoke_proves_minimal_program` | 276.58 | 1279.90 | -78.39% | `faster_default` |
| `dsl_v2_non_halting_allowed_when_must_halt_false` | 131.81 | 102.55 | +28.53% | `slower_default` |
| `dsl_v2_halt_minimal_program_proves_and_verifies` | 125.01 | 102.79 | +21.62% | `slower_default` |

## Gate Verdict

- Overall: **FAIL**
- Check 1 (no test slower than +10%): FAIL
- Check 2 (at least one test >=5% faster in default): PASS
