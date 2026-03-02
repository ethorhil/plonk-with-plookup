fn main() {
    println!("No automatic proving in `main`.");
    println!("Use targeted tests instead, for example:");
    println!("  cargo test zkvm_demo_sanity_checks");
    println!("  cargo test zkvm_complex_program_builds");
    println!("  cargo test zkvm_branching_program_builds_for_both_paths");
    println!("  cargo test zkvm_new_opcodes_program_builds");
    println!("  cargo test zkvm_assert_eq_opcode_panics_on_mismatch");
    println!("  cargo test zkvm_demo_proves_and_verifies -- --ignored");
    println!("  cargo test zkvm_complex_program_proves_and_verifies -- --ignored");
    println!("  cargo test zkvm_branching_program_proves_zero_path -- --ignored");
    println!("  cargo test zkvm_branching_program_proves_nonzero_path -- --ignored");
    println!("  cargo test zkvm_new_opcodes_program_proves_and_verifies -- --ignored");
}
