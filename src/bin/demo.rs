fn main() {
    println!("No automatic proving in `main`.");
    println!("Tier 1 (fast):");
    println!("  cargo test");
    println!("Tier 2 (medium proving smoke):");
    println!("  cargo test dsl_smoke_proves_minimal_program -- --ignored");
    println!("  cargo test dsl_ram_roundtrip_rejects_wrong_expected_output -- --ignored");
    println!("Tier 3 (long proving):");
    println!("  cargo test dsl_program_proves_and_verifies -- --ignored");
    println!("  cargo test dsl_ram_roundtrip_proves_and_verifies -- --ignored");
    println!("  cargo test zkvm_demo_proves_and_verifies -- --ignored");
    println!("  cargo test zkvm_new_opcodes_program_proves_and_verifies -- --ignored");
}
