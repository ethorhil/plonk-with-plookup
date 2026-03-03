use ark_test_curves::bls12_381::Fr;
use plonk_with_plookup::circuit::Circuit;
use plonk_with_plookup::prover::prover_algo;
use plonk_with_plookup::setup::Setup;
use plonk_with_plookup::verifier::verifier_algo;
use profile::ScopedTimer;

mod circuit;
mod dsl;
mod profile;
mod vm;

pub use dsl::{parse_program, DslError};
pub use vm::{
    branching_program, complex_program, demo_program, Instr, Op, Program, MEM_SIZE, PROG_LEN,
    REG_COUNT, STEPS,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VmPublicIo {
    pub x: i32,
    pub expected_r2: i32,
    pub must_halt: bool,
}

pub struct BuiltZkvm {
    pub program: Program,
    pub circuit: Circuit<'static>,
    pub witness: Vec<Fr>,
    pub public_inputs: Vec<Fr>,
    pub n: usize,
    pub output_check_row: usize,
}

pub fn build_demo_instance(x: i64) -> BuiltZkvm {
    let program = demo_program();
    build_instance(&program, x, 10)
}

pub fn build_instance(program: &[Instr], x: i64, expected_r2: i32) -> BuiltZkvm {
    build_instance_with_steps(program, x, expected_r2, program.len())
}

pub fn build_instance_with_steps(
    program: &[Instr],
    x: i64,
    expected_r2: i32,
    max_steps: usize,
) -> BuiltZkvm {
    let _timer = ScopedTimer::new("build.instance.legacy");
    circuit::compile::build_zkvm_instance(program, x, expected_r2, max_steps)
}

pub fn build_instance_with_steps_v2(
    program: &[Instr],
    witness_x: i64,
    public: VmPublicIo,
    max_steps: usize,
) -> BuiltZkvm {
    let _timer = ScopedTimer::new("build.instance.v2");
    circuit::compile::build_zkvm_instance_v2(program, witness_x, public, max_steps)
}

pub fn build_instance_from_dsl(
    src: &str,
    x: i64,
    expected_r2: i32,
    max_steps: usize,
) -> Result<BuiltZkvm, DslError> {
    let program = parse_program(src)?;
    Ok(build_instance_with_steps(
        &program,
        x,
        expected_r2,
        max_steps,
    ))
}

pub fn build_instance_from_dsl_v2(
    src: &str,
    witness_x: i64,
    public: VmPublicIo,
    max_steps: usize,
) -> Result<BuiltZkvm, DslError> {
    let program = parse_program(src)?;
    Ok(build_instance_with_steps_v2(
        &program, witness_x, public, max_steps,
    ))
}

pub fn prove_and_verify_with_steps(program: &[Instr], x: i64, expected_r2: i32, max_steps: usize) {
    let instance = build_instance_with_steps(program, x, expected_r2, max_steps);
    prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

pub fn prove_and_verify_with_steps_v2(
    program: &[Instr],
    witness_x: i64,
    public: VmPublicIo,
    max_steps: usize,
) {
    let instance = build_instance_with_steps_v2(program, witness_x, public, max_steps);
    prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

pub fn prove_and_verify_demo(x: i64) {
    let instance = build_demo_instance(x);
    prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

pub fn prove_and_verify(mut circuit: Circuit<'static>, witness: Vec<Fr>, public_inputs: Vec<Fr>) {
    let _total_timer = ScopedTimer::new("prove_and_verify.total");
    let n = circuit.len();
    let setup = {
        let _timer = ScopedTimer::new("zkvm.setup.process");
        Setup::process(&mut circuit)
    };
    let proof = {
        let _timer = ScopedTimer::new("zkvm.prover.total");
        prover_algo(witness, public_inputs.clone(), &setup, circuit)
    };
    {
        let _timer = ScopedTimer::new("zkvm.verifier.core");
        verifier_algo(
            proof,
            n,
            public_inputs,
            setup.pub_gate_position,
            setup.verifier_prep,
            setup.perm_precomp.k,
        );
    }
}
