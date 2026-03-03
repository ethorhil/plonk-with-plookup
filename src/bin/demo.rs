fn main() {
    println!("No automatic proving in `main`.");
    println!("Tier 1 (fast, both modes):");
    println!("  cargo test");
    println!("  cargo test --features vm-legacy-no-lookups");
    println!("Tier 2 (medium proving smoke, both modes):");
    println!("  cargo test dsl_smoke_proves_minimal_program -- --ignored");
    println!("  cargo test --features vm-legacy-no-lookups dsl_smoke_proves_minimal_program -- --ignored");
    println!("  cargo test dsl_v2_halt_minimal_program_proves_and_verifies -- --ignored");
    println!("  cargo test --features vm-legacy-no-lookups dsl_v2_halt_minimal_program_proves_and_verifies -- --ignored");
    println!("  cargo test dsl_v2_non_halting_allowed_when_must_halt_false -- --ignored");
    println!("  cargo test --features vm-legacy-no-lookups dsl_v2_non_halting_allowed_when_must_halt_false -- --ignored");
    println!("  perf harness: bash scripts/perf_medium_matrix.sh");
    println!("Tier 3 (long proving):");
    println!("  cargo test dsl_program_proves_and_verifies -- --ignored");
    println!("  cargo test dsl_ram_roundtrip_proves_and_verifies -- --ignored");
    println!("  cargo test zkvm_demo_proves_and_verifies -- --ignored");
    println!("  cargo test zkvm_new_opcodes_program_proves_and_verifies -- --ignored");
}
