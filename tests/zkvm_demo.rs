use ark_test_curves::bls12_381::Fr;
use plonk_with_plookup::prover::{prover_algo, Proof};
use plonk_with_plookup::setup::Setup;
use plonk_with_plookup::verifier::verifier_algo;

fn lookups_enabled() -> bool {
    !cfg!(feature = "vm-legacy-no-lookups")
}

fn has_lookup_rows(instance: &zk_vm_th::BuiltZkvm) -> bool {
    instance.circuit.get_gates_matrix()[5]
        .iter()
        .any(|value| *value == Fr::from(1))
}

fn prove_with_fresh_setup(instance: zk_vm_th::BuiltZkvm) -> (Proof, usize, Vec<Fr>, Setup) {
    let mut circuit = instance.circuit;
    let n = circuit.len();
    let setup = Setup::process(&mut circuit);
    let proof = prover_algo(
        instance.witness,
        instance.public_inputs.clone(),
        &setup,
        circuit,
    );
    (proof, n, instance.public_inputs, setup)
}

fn verify_with_setup(proof: Proof, n: usize, public_inputs: Vec<Fr>, setup: &Setup) {
    verifier_algo(
        proof,
        n,
        public_inputs,
        setup.pub_gate_position.clone(),
        setup.verifier_prep.clone(),
        setup.perm_precomp.k,
    );
}

fn new_opcodes_program() -> zk_vm_th::Program {
    vec![
        zk_vm_th::Instr {
            op: zk_vm_th::Op::LoadImm,
            dst: 2,
            src0: 0,
            src1: 5,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Mov,
            dst: 3,
            src0: 2,
            src1: 0,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::AssertEq,
            dst: 0,
            src0: 3,
            src1: 2,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Jmp,
            dst: 3,
            src0: 0,
            src1: 0,
        },
    ]
}

fn ram_program() -> zk_vm_th::Program {
    vec![
        zk_vm_th::Instr {
            op: zk_vm_th::Op::LoadImm,
            dst: 3,
            src0: 0,
            src1: 0,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::LoadImm,
            dst: 2,
            src0: 0,
            src1: 7,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::StoreM,
            dst: 0,
            src0: 3,
            src1: 2,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::LoadImm,
            dst: 2,
            src0: 0,
            src1: 0,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::LoadM,
            dst: 2,
            src0: 3,
            src1: 0,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Add,
            dst: 2,
            src0: 2,
            src1: 1,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Jmp,
            dst: 6,
            src0: 0,
            src1: 0,
        },
    ]
}

fn halt_program() -> zk_vm_th::Program {
    vec![
        zk_vm_th::Instr {
            op: zk_vm_th::Op::LoadImm,
            dst: 2,
            src0: 0,
            src1: 5,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Halt,
            dst: 0,
            src0: 0,
            src1: 0,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::LoadImm,
            dst: 2,
            src0: 0,
            src1: 99,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Jmp,
            dst: 3,
            src0: 0,
            src1: 0,
        },
    ]
}

#[test]
#[ignore = "expensive proving path"]
fn zkvm_demo_proves_and_verifies() {
    let (proof, n, public_inputs, setup) = prove_with_fresh_setup(zk_vm_th::build_demo_instance(3));
    verify_with_setup(proof.clone(), n, public_inputs.clone(), &setup);

    let mut bad_public_inputs = public_inputs;
    *bad_public_inputs
        .last_mut()
        .expect("expected at least one public input") += Fr::from(1);

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        verify_with_setup(proof, n, bad_public_inputs, &setup);
    }));
    assert!(
        result.is_err(),
        "verifier unexpectedly accepted wrong public inputs"
    );
}

#[test]
#[ignore = "expensive proving path"]
#[should_panic]
fn zkvm_demo_rejects_corrupted_witness() {
    let mut instance = zk_vm_th::build_demo_instance(3);

    // Corrupt an intermediate register value (trace tampering), not just the final output check.
    let target_wire = "r2_s2";
    let wires = instance.circuit.get_wires();
    let idx = wires
        .iter()
        .position(|w| *w == target_wire)
        .expect("wire not found in circuit");
    instance.witness[idx] += Fr::from(1);

    zk_vm_th::prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

#[test]
fn zkvm_demo_sanity_checks() {
    let instance = zk_vm_th::build_demo_instance(3);
    assert!(instance.n.is_power_of_two());
    assert_eq!(instance.circuit.len(), instance.n);
    assert_eq!(instance.circuit.table.len(), instance.n);
}

#[test]
#[ignore = "expensive proving path"]
fn zkvm_universal_circuit_accepts_different_program_with_same_setup() {
    let (proof1, n, public_inputs1, setup) =
        prove_with_fresh_setup(zk_vm_th::build_demo_instance(3));
    verify_with_setup(proof1, n, public_inputs1, &setup);

    let program2 = zk_vm_th::complex_program();
    let instance2 = zk_vm_th::build_instance(&program2, 3, 20);
    let mut circuit2 = instance2.circuit;
    circuit2.get_mut_table().generate_table_polys();

    let proof2 = prover_algo(
        instance2.witness,
        instance2.public_inputs.clone(),
        &setup,
        circuit2,
    );
    verify_with_setup(proof2, n, instance2.public_inputs, &setup);
}

#[test]
#[ignore = "expensive proving path"]
fn zkvm_complex_program_proves_and_verifies() {
    let program = zk_vm_th::complex_program();
    let instance = zk_vm_th::build_instance(&program, 3, 20);
    zk_vm_th::prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

#[test]
#[ignore = "expensive proving path"]
fn zkvm_branching_program_proves_zero_path() {
    let program = zk_vm_th::branching_program();
    let instance = zk_vm_th::build_instance(&program, 0, 0);
    zk_vm_th::prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

#[test]
#[ignore = "expensive proving path"]
fn zkvm_branching_program_proves_nonzero_path() {
    let program = zk_vm_th::branching_program();
    let instance = zk_vm_th::build_instance(&program, 7, 1);
    zk_vm_th::prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

#[test]
fn zkvm_public_inputs_match_program_encoding() {
    let program = zk_vm_th::complex_program();
    let instance = zk_vm_th::build_instance(&program, 3, 20);

    assert_eq!(
        instance.public_inputs.len(),
        instance.circuit.pub_gate_position.len()
    );

    let expected: Vec<Fr> = vec![
        // step 0: Add dst=2 src0=0 src1=1
        Fr::from(0),
        Fr::from(2),
        Fr::from(0),
        Fr::from(1),
        // step 1: Add dst=3 src0=2 src1=1
        Fr::from(0),
        Fr::from(3),
        Fr::from(2),
        Fr::from(1),
        // step 2: Mul dst=2 src0=2 src1=3
        Fr::from(1),
        Fr::from(2),
        Fr::from(2),
        Fr::from(3),
        // step 3: Nop dst=0 src0=0 src1=0
        Fr::from(2),
        Fr::from(0),
        Fr::from(0),
        Fr::from(0),
        // expected final r2
        Fr::from(20),
    ];

    assert_eq!(instance.public_inputs, expected);
}

#[test]
fn zkvm_lookup_default_parity_matches_feature_flag() {
    let demo = zk_vm_th::build_demo_instance(3);
    let complex_program = zk_vm_th::complex_program();
    let complex = zk_vm_th::build_instance(&complex_program, 3, 20);
    assert_eq!(has_lookup_rows(&demo), lookups_enabled());
    assert_eq!(has_lookup_rows(&complex), lookups_enabled());
}

#[cfg(not(feature = "vm-legacy-no-lookups"))]
#[test]
fn zkvm_lookup_row_budget_regression_guard() {
    let demo = zk_vm_th::build_demo_instance(3);
    let ram_program = ram_program();
    let ram = zk_vm_th::build_instance_with_steps(&ram_program, 3, 8, 7);

    // Baseline after runtime PC-index lookup encoding (March 3, 2026).
    assert_eq!(demo.n, 2048);
    assert_eq!(ram.n, 4096);
}

#[test]
fn zkvm_v2_public_inputs_include_r0_output_and_must_halt() {
    let program = halt_program();
    let instance = zk_vm_th::build_instance_with_steps_v2(
        &program,
        3,
        zk_vm_th::VmPublicIo {
            x: 3,
            expected_r2: 5,
            must_halt: true,
        },
        6,
    );

    let base = program.len() * 4;
    assert_eq!(instance.public_inputs.len(), base + 3);
    assert_eq!(instance.public_inputs[base], Fr::from(3));
    assert_eq!(instance.public_inputs[base + 1], Fr::from(5));
    assert_eq!(instance.public_inputs[base + 2], Fr::from(1));
}

#[test]
#[should_panic]
fn zkvm_v2_rejects_must_halt_when_program_does_not_halt() {
    let program: zk_vm_th::Program = vec![zk_vm_th::Instr {
        op: zk_vm_th::Op::Jmp,
        dst: 0,
        src0: 0,
        src1: 0,
    }];
    let _ = zk_vm_th::build_instance_with_steps_v2(
        &program,
        3,
        zk_vm_th::VmPublicIo {
            x: 3,
            expected_r2: 0,
            must_halt: true,
        },
        5,
    );
}

#[test]
fn zkvm_circuit_shape_is_constant_across_programs() {
    let a = zk_vm_th::build_demo_instance(3);
    let b_program = zk_vm_th::complex_program();
    let b = zk_vm_th::build_instance(&b_program, 3, 20);

    assert_eq!(a.n, b.n);
    assert_eq!(a.circuit.len(), b.circuit.len());
    assert_eq!(
        a.circuit.pub_gate_position.len(),
        b.circuit.pub_gate_position.len()
    );
}

#[test]
fn zkvm_complex_program_builds() {
    let program = zk_vm_th::complex_program();
    let instance = zk_vm_th::build_instance(&program, 3, 20);
    assert!(instance.n.is_power_of_two());
    assert_eq!(instance.circuit.len(), instance.n);
}

#[test]
fn zkvm_branching_program_builds_for_both_paths() {
    let program = zk_vm_th::branching_program();

    let zero_path = zk_vm_th::build_instance(&program, 0, 0);
    assert!(zero_path.n.is_power_of_two());

    let non_zero_path = zk_vm_th::build_instance(&program, 7, 1);
    assert_eq!(zero_path.n, non_zero_path.n);
}

#[test]
fn zkvm_new_opcodes_program_builds() {
    let program = new_opcodes_program();

    let instance = zk_vm_th::build_instance(&program, 0, 5);
    assert!(instance.n.is_power_of_two());
    assert_eq!(instance.circuit.len(), instance.n);
}

#[test]
fn zkvm_ram_program_builds() {
    let program = ram_program();

    let instance = zk_vm_th::build_instance_with_steps(&program, 3, 8, 7);
    assert!(instance.n.is_power_of_two());
    assert_eq!(instance.circuit.len(), instance.n);
}

#[test]
#[ignore = "expensive proving path"]
fn zkvm_new_opcodes_program_proves_and_verifies() {
    let program = new_opcodes_program();

    let instance = zk_vm_th::build_instance(&program, 0, 5);
    zk_vm_th::prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

#[test]
#[should_panic]
fn zkvm_assert_eq_opcode_panics_on_mismatch() {
    let program: zk_vm_th::Program = vec![
        zk_vm_th::Instr {
            op: zk_vm_th::Op::LoadImm,
            dst: 2,
            src0: 0,
            src1: 5,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Mov,
            dst: 3,
            src0: 1,
            src1: 0,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::AssertEq,
            dst: 0,
            src0: 3,
            src1: 2,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Nop,
            dst: 0,
            src0: 0,
            src1: 0,
        },
    ];

    let _ = zk_vm_th::build_instance(&program, 0, 5);
}

#[test]
#[should_panic]
fn zkvm_branching_program_rejects_wrong_expected_output() {
    let program = zk_vm_th::branching_program();
    let _ = zk_vm_th::build_instance(&program, 7, 0);
}

#[test]
#[should_panic]
fn zkvm_rejects_invalid_register_index() {
    let program: zk_vm_th::Program = vec![
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Add,
            dst: 4,
            src0: 0,
            src1: 1,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Nop,
            dst: 0,
            src0: 0,
            src1: 0,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Nop,
            dst: 0,
            src0: 0,
            src1: 0,
        },
        zk_vm_th::Instr {
            op: zk_vm_th::Op::Nop,
            dst: 0,
            src0: 0,
            src1: 0,
        },
    ];

    let _ = zk_vm_th::build_instance(&program, 3, 0);
}
