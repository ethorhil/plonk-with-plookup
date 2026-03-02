use ark_test_curves::bls12_381::Fr;
use plonk_with_plookup::circuit::{Circuit, Operation};
use plonk_with_plookup::prover::prover_algo;
use plonk_with_plookup::setup::Setup;
use plonk_with_plookup::verifier::verifier_algo;

#[test]
fn backend_smoke_mul_proves_and_verifies() {
    let mut circuit: Circuit<'static> = Circuit::new();

    // Row 0: c = a * b (3 * 4 = 12)
    circuit.add_constraint("a0", Operation::Mul, "b0", "c0");
    circuit
        .get_mut_table()
        .insert(Fr::from(0), Fr::from(0), Fr::from(0));

    // Row 1: padding to make n a power-of-two.
    circuit.add_constraint("a1", Operation::Empty, "b1", "c1");
    circuit
        .get_mut_table()
        .insert(Fr::from(0), Fr::from(0), Fr::from(0));

    let n = circuit.len();
    assert!(n.is_power_of_two());
    assert_eq!(circuit.table.len(), n);

    let a_vals = vec![Fr::from(3), Fr::from(0)];
    let b_vals = vec![Fr::from(4), Fr::from(0)];
    let c_vals = vec![Fr::from(12), Fr::from(0)];

    let mut witness = Vec::with_capacity(3 * n);
    witness.extend_from_slice(&a_vals);
    witness.extend_from_slice(&b_vals);
    witness.extend_from_slice(&c_vals);

    let setup = Setup::process(&mut circuit);
    let proof = prover_algo(witness, vec![], &setup, circuit);
    verifier_algo(
        proof,
        n,
        vec![],
        setup.pub_gate_position,
        setup.verifier_prep,
        setup.perm_precomp.k,
    );
}
