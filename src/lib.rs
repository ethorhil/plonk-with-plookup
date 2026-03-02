use ark_ff::Field;
use ark_test_curves::bls12_381::Fr;
use plonk_with_plookup::circuit::{Circuit, Operation};
use plonk_with_plookup::prover::prover_algo;
use plonk_with_plookup::setup::Setup;
use plonk_with_plookup::verifier::verifier_algo;
use std::collections::HashMap;

pub const STEPS: usize = 4;
pub const REG_COUNT: usize = 4;
pub const PROG_LEN: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Op {
    Add = 0,
    Mul = 1,
    Nop = 2,
    Cjmp = 3,
    IsZero = 4,
    LoadImm = 5,
    AssertEq = 6,
    Jmp = 7,
    Mov = 8,
}

impl Op {
    fn code(self) -> i32 {
        self as i32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instr {
    pub op: Op,
    pub dst: usize,
    pub src0: usize,
    pub src1: i32,
}

pub type Program = [Instr; PROG_LEN];

pub fn demo_program() -> Program {
    [
        Instr {
            op: Op::Mul,
            dst: 2,
            src0: 0,
            src1: 0,
        },
        Instr {
            op: Op::Add,
            dst: 2,
            src0: 2,
            src1: 1,
        },
        Instr {
            op: Op::Nop,
            dst: 0,
            src0: 0,
            src1: 0,
        },
        Instr {
            op: Op::Nop,
            dst: 0,
            src0: 0,
            src1: 0,
        },
    ]
}

pub fn complex_program() -> Program {
    [
        Instr {
            op: Op::Add,
            dst: 2,
            src0: 0,
            src1: 1,
        }, // r2 = x + 1
        Instr {
            op: Op::Add,
            dst: 3,
            src0: 2,
            src1: 1,
        }, // r3 = x + 2
        Instr {
            op: Op::Mul,
            dst: 2,
            src0: 2,
            src1: 3,
        }, // r2 = (x + 1)(x + 2)
        Instr {
            op: Op::Nop,
            dst: 0,
            src0: 0,
            src1: 0,
        },
    ]
}

pub fn branching_program() -> Program {
    [
        Instr {
            op: Op::IsZero,
            dst: 3,
            src0: 0,
            src1: 0,
        }, // r3 = (x == 0)
        Instr {
            op: Op::Cjmp,
            dst: 3,
            src0: 3,
            src1: 0,
        }, // if r3 == 1 then jump to pc=3
        Instr {
            op: Op::Add,
            dst: 2,
            src0: 2,
            src1: 1,
        }, // r2 += 1
        Instr {
            op: Op::Nop,
            dst: 0,
            src0: 0,
            src1: 0,
        },
    ]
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
    build_instance(&demo_program(), x, 10)
}

pub fn build_instance(program: &Program, x: i64, expected_r2: i32) -> BuiltZkvm {
    build_zkvm_instance(program, x, expected_r2)
}

pub fn prove_and_verify_demo(x: i64) {
    let instance = build_demo_instance(x);
    prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

pub fn prove_and_verify(mut circuit: Circuit<'static>, witness: Vec<Fr>, public_inputs: Vec<Fr>) {
    let n = circuit.len();
    let setup = Setup::process(&mut circuit);
    let proof = prover_algo(witness, public_inputs.clone(), &setup, circuit);
    verifier_algo(
        proof,
        n,
        public_inputs,
        setup.pub_gate_position,
        setup.verifier_prep,
        setup.perm_precomp.k,
    );
}

struct ExecutionTrace {
    regs: Vec<[Fr; REG_COUNT]>,
    pcs: Vec<usize>,
}

fn build_zkvm_instance(program: &Program, x: i64, expected_r2: i32) -> BuiltZkvm {
    for instr in program {
        assert!(instr.dst < REG_COUNT || matches!(instr.op, Op::Cjmp | Op::Jmp));
        if matches!(instr.op, Op::Cjmp | Op::Jmp) {
            assert!(instr.dst < PROG_LEN, "jump target must be in program range");
        }
        assert!(instr.src0 < REG_COUNT);
        if matches!(instr.op, Op::Add | Op::Mul | Op::AssertEq) {
            let _ = src1_register_index(instr.src1);
        }
    }

    let x_i32: i32 = x.try_into().expect("x must fit in i32 for this toy VM");
    let x_fr = Fr::from(x_i32);
    let expected_r2_fr = Fr::from(expected_r2);

    let trace = execute(program, x_fr);
    assert_eq!(trace.regs.len(), STEPS + 1);
    assert_eq!(trace.pcs.len(), STEPS + 1);

    let reg_labels = make_reg_labels();
    let pc_labels = make_pc_labels();

    let mut builder = PlonkBuilder::new();

    let mut op_pub_labels = [""; PROG_LEN];
    let mut dst_pub_labels = [""; PROG_LEN];
    let mut src0_pub_labels = [""; PROG_LEN];
    let mut src1_pub_labels = [""; PROG_LEN];
    let mut op_pub_vals = [Fr::from(0); PROG_LEN];
    let mut dst_pub_vals = [Fr::from(0); PROG_LEN];
    let mut src0_pub_vals = [Fr::from(0); PROG_LEN];
    let mut src1_pub_vals = [Fr::from(0); PROG_LEN];

    for slot in 0..PROG_LEN {
        let instr = program[slot];
        let op_label = leak(format!("prog_op_{slot}"));
        let dst_label = leak(format!("prog_dst_{slot}"));
        let src0_label = leak(format!("prog_src0_{slot}"));
        let src1_label = leak(format!("prog_src1_{slot}"));

        let op_val = Fr::from(instr.op.code());
        let dst_val = Fr::from(instr.dst as i32);
        let src0_val = Fr::from(instr.src0 as i32);
        let src1_val = Fr::from(instr.src1);

        builder.public_input(op_label, op_val);
        builder.public_input(dst_label, dst_val);
        builder.public_input(src0_label, src0_val);
        builder.public_input(src1_label, src1_val);

        op_pub_labels[slot] = op_label;
        dst_pub_labels[slot] = dst_label;
        src0_pub_labels[slot] = src0_label;
        src1_pub_labels[slot] = src1_label;

        op_pub_vals[slot] = op_val;
        dst_pub_vals[slot] = dst_val;
        src0_pub_vals[slot] = src0_val;
        src1_pub_vals[slot] = src1_val;
    }

    let out_pub_label: &'static str = "pi_out_r2";
    builder.public_input(out_pub_label, expected_r2_fr);

    builder.const_i32("zero", 0);
    builder.const_i32("one", 1);
    builder.const_i32("two", 2);
    builder.const_i32("three", 3);
    builder.const_i32("four", 4);
    builder.const_i32("five", 5);
    builder.const_i32("six", 6);
    builder.const_i32("seven", 7);
    builder.const_i32("eight", 8);
    builder.const_i32("minus_one", -1);

    builder.const_i32(reg_labels[0][1], 1);
    builder.const_i32(reg_labels[0][2], 0);
    builder.const_i32(reg_labels[0][3], 0);

    for pc_slot in 0..PROG_LEN {
        builder.const_i32(pc_labels[0][pc_slot], if pc_slot == 0 { 1 } else { 0 });
    }

    for step in 0..STEPS {
        let regs_old = trace.regs[step];
        let pc_idx = trace.pcs[step];
        let instr = program[pc_idx];

        let pc_bits = one_hot4_with_labels(&pc_labels[step], pc_idx);
        enforce_sum_one_4(
            &mut builder,
            &pc_bits,
            leak(format!("pc_sum_s{step}")),
            leak(format!("pc_sum_s{step}_tmp")),
        );
        for bit in pc_bits {
            builder.boolean(bit.0, bit.1);
        }

        let fetched_op = select_4(
            &mut builder,
            step,
            "fetch_op",
            &pc_bits,
            &op_pub_labels,
            &op_pub_vals,
        );
        let fetched_dst = select_4(
            &mut builder,
            step,
            "fetch_dst",
            &pc_bits,
            &dst_pub_labels,
            &dst_pub_vals,
        );
        let fetched_src0 = select_4(
            &mut builder,
            step,
            "fetch_src0",
            &pc_bits,
            &src0_pub_labels,
            &src0_pub_vals,
        );
        let fetched_src1 = select_4(
            &mut builder,
            step,
            "fetch_src1",
            &pc_bits,
            &src1_pub_labels,
            &src1_pub_vals,
        );

        let op_bits = one_hot9(step, "op", instr.op.code() as usize);
        for bit in op_bits {
            builder.boolean(bit.0, bit.1);
        }
        enforce_sum_one_9(
            &mut builder,
            &op_bits,
            leak(format!("op_sum_s{step}")),
            leak(format!("op_sum_s{step}_tmp")),
        );

        let op_nop_x2 = builder.mul(
            op_bits[2].0,
            op_bits[2].1,
            "two",
            Fr::from(2),
            leak(format!("op_nop_x2_s{step}")),
        );
        let op_cjmp_x3 = builder.mul(
            op_bits[3].0,
            op_bits[3].1,
            "three",
            Fr::from(3),
            leak(format!("op_cjmp_x3_s{step}")),
        );
        let op_iszero_x4 = builder.mul(
            op_bits[4].0,
            op_bits[4].1,
            "four",
            Fr::from(4),
            leak(format!("op_iszero_x4_s{step}")),
        );
        let op_loadimm_x5 = builder.mul(
            op_bits[5].0,
            op_bits[5].1,
            "five",
            Fr::from(5),
            leak(format!("op_loadimm_x5_s{step}")),
        );
        let op_asserteq_x6 = builder.mul(
            op_bits[6].0,
            op_bits[6].1,
            "six",
            Fr::from(6),
            leak(format!("op_asserteq_x6_s{step}")),
        );
        let op_jmp_x7 = builder.mul(
            op_bits[7].0,
            op_bits[7].1,
            "seven",
            Fr::from(7),
            leak(format!("op_jmp_x7_s{step}")),
        );
        let op_mov_x8 = builder.mul(
            op_bits[8].0,
            op_bits[8].1,
            "eight",
            Fr::from(8),
            leak(format!("op_mov_x8_s{step}")),
        );
        let op_num_tmp = builder.add(
            op_bits[1].0,
            op_bits[1].1,
            leak(format!("op_nop_x2_s{step}")),
            op_nop_x2,
            leak(format!("op_num_tmp_s{step}")),
        );
        let op_num_tmp2 = builder.add(
            leak(format!("op_num_tmp_s{step}")),
            op_num_tmp,
            leak(format!("op_cjmp_x3_s{step}")),
            op_cjmp_x3,
            leak(format!("op_num_tmp2_s{step}")),
        );
        let op_num = builder.add(
            leak(format!("op_num_tmp2_s{step}")),
            op_num_tmp2,
            leak(format!("op_iszero_x4_s{step}")),
            op_iszero_x4,
            leak(format!("op_num_tmp3_s{step}")),
        );
        let op_num = builder.add(
            leak(format!("op_num_tmp3_s{step}")),
            op_num,
            leak(format!("op_loadimm_x5_s{step}")),
            op_loadimm_x5,
            leak(format!("op_num_tmp4_s{step}")),
        );
        let op_num = builder.add(
            leak(format!("op_num_tmp4_s{step}")),
            op_num,
            leak(format!("op_asserteq_x6_s{step}")),
            op_asserteq_x6,
            leak(format!("op_num_tmp5_s{step}")),
        );
        let op_num = builder.add(
            leak(format!("op_num_tmp5_s{step}")),
            op_num,
            leak(format!("op_jmp_x7_s{step}")),
            op_jmp_x7,
            leak(format!("op_num_tmp6_s{step}")),
        );
        let op_num = builder.add(
            leak(format!("op_num_tmp6_s{step}")),
            op_num,
            leak(format!("op_mov_x8_s{step}")),
            op_mov_x8,
            leak(format!("op_num_s{step}")),
        );
        builder.equal(
            leak(format!("op_num_s{step}")),
            op_num,
            fetched_op.0,
            fetched_op.1,
        );

        let dst_bits = one_hot4(step, "dst", instr.dst);
        let src0_bits = one_hot4(step, "src0", instr.src0);
        let src1_bits = one_hot4(
            step,
            "src1",
            if matches!(instr.op, Op::Add | Op::Mul | Op::AssertEq) {
                src1_register_index(instr.src1)
            } else {
                0
            },
        );

        enforce_index_bits(
            &mut builder,
            step,
            "dst",
            &dst_bits,
            fetched_dst.0,
            fetched_dst.1,
        );
        enforce_index_bits(
            &mut builder,
            step,
            "src0",
            &src0_bits,
            fetched_src0.0,
            fetched_src0.1,
        );
        let src1_reg_use_tmp_label = leak(format!("src1_reg_use_tmp_s{step}"));
        let src1_reg_use_label = leak(format!("src1_reg_use_s{step}"));
        let src1_reg_use_tmp = builder.add(
            op_bits[0].0,
            op_bits[0].1,
            op_bits[1].0,
            op_bits[1].1,
            src1_reg_use_tmp_label,
        );
        let src1_reg_use = builder.add(
            src1_reg_use_tmp_label,
            src1_reg_use_tmp,
            op_bits[6].0,
            op_bits[6].1,
            src1_reg_use_label,
        );
        enforce_index_bits_gated(
            &mut builder,
            step,
            "src1",
            &src1_bits,
            fetched_src1.0,
            fetched_src1.1,
            src1_reg_use_label,
            src1_reg_use,
        );

        let src0_val = select_4(
            &mut builder,
            step,
            "sel_src0",
            &src0_bits,
            &reg_labels[step],
            &regs_old,
        );
        let src1_reg_val = select_4(
            &mut builder,
            step,
            "sel_src1",
            &src1_bits,
            &reg_labels[step],
            &regs_old,
        );
        let dst_old_val = select_4(
            &mut builder,
            step,
            "sel_dst_old",
            &dst_bits,
            &reg_labels[step],
            &regs_old,
        );

        let iszero_z_label = leak(format!("iszero_z_s{step}"));
        let iszero_z_val = if src0_val.1 == Fr::from(0) {
            Fr::from(1)
        } else {
            Fr::from(0)
        };
        let iszero_inv_label = leak(format!("iszero_inv_s{step}"));
        let iszero_inv_val = if src0_val.1 == Fr::from(0) {
            Fr::from(0)
        } else {
            src0_val.1.inverse().unwrap()
        };
        builder.boolean(iszero_z_label, iszero_z_val);
        builder.mul(src0_val.0, src0_val.1, iszero_z_label, iszero_z_val, "zero");
        let neg_z = builder.mul(
            iszero_z_label,
            iszero_z_val,
            "minus_one",
            Fr::from(-1),
            leak(format!("neg_iszero_z_s{step}")),
        );
        let _one_minus_z = builder.add(
            "one",
            Fr::from(1),
            leak(format!("neg_iszero_z_s{step}")),
            neg_z,
            leak(format!("one_minus_iszero_z_s{step}")),
        );
        builder.mul(
            src0_val.0,
            src0_val.1,
            iszero_inv_label,
            iszero_inv_val,
            leak(format!("one_minus_iszero_z_s{step}")),
        );
        builder.record_wire(iszero_inv_label, iszero_inv_val);

        let add_res = builder.add(
            src0_val.0,
            src0_val.1,
            src1_reg_val.0,
            src1_reg_val.1,
            leak(format!("add_res_s{step}")),
        );
        let mul_res = builder.mul(
            src0_val.0,
            src0_val.1,
            src1_reg_val.0,
            src1_reg_val.1,
            leak(format!("mul_res_s{step}")),
        );
        let neg_src1_assert = builder.mul(
            src1_reg_val.0,
            src1_reg_val.1,
            "minus_one",
            Fr::from(-1),
            leak(format!("neg_src1_assert_s{step}")),
        );
        let assert_diff = builder.add(
            src0_val.0,
            src0_val.1,
            leak(format!("neg_src1_assert_s{step}")),
            neg_src1_assert,
            leak(format!("assert_diff_s{step}")),
        );
        let gated_assert_diff = builder.mul(
            op_bits[6].0,
            op_bits[6].1,
            leak(format!("assert_diff_s{step}")),
            assert_diff,
            leak(format!("gated_assert_diff_s{step}")),
        );
        builder.assert_zero(
            leak(format!("gated_assert_diff_s{step}")),
            gated_assert_diff,
        );

        let term_add = builder.mul(
            op_bits[0].0,
            op_bits[0].1,
            leak(format!("add_res_s{step}")),
            add_res,
            leak(format!("term_add_s{step}")),
        );
        let term_mul = builder.mul(
            op_bits[1].0,
            op_bits[1].1,
            leak(format!("mul_res_s{step}")),
            mul_res,
            leak(format!("term_mul_s{step}")),
        );
        let term_iszero = builder.mul(
            op_bits[4].0,
            op_bits[4].1,
            iszero_z_label,
            iszero_z_val,
            leak(format!("term_iszero_s{step}")),
        );
        let term_loadimm = builder.mul(
            op_bits[5].0,
            op_bits[5].1,
            fetched_src1.0,
            fetched_src1.1,
            leak(format!("term_loadimm_s{step}")),
        );
        let term_mov = builder.mul(
            op_bits[8].0,
            op_bits[8].1,
            src0_val.0,
            src0_val.1,
            leak(format!("term_mov_s{step}")),
        );
        let hold_tmp = builder.add(
            op_bits[2].0,
            op_bits[2].1,
            op_bits[3].0,
            op_bits[3].1,
            leak(format!("hold_tmp_s{step}")),
        );
        let hold_tmp2 = builder.add(
            leak(format!("hold_tmp_s{step}")),
            hold_tmp,
            op_bits[6].0,
            op_bits[6].1,
            leak(format!("hold_tmp2_s{step}")),
        );
        let hold = builder.add(
            leak(format!("hold_tmp2_s{step}")),
            hold_tmp2,
            op_bits[7].0,
            op_bits[7].1,
            leak(format!("hold_s{step}")),
        );
        let term_hold = builder.mul(
            leak(format!("hold_s{step}")),
            hold,
            dst_old_val.0,
            dst_old_val.1,
            leak(format!("term_hold_s{step}")),
        );

        let res_tmp = builder.add(
            leak(format!("term_add_s{step}")),
            term_add,
            leak(format!("term_mul_s{step}")),
            term_mul,
            leak(format!("res_tmp_s{step}")),
        );
        let res_tmp2 = builder.add(
            leak(format!("res_tmp_s{step}")),
            res_tmp,
            leak(format!("term_iszero_s{step}")),
            term_iszero,
            leak(format!("res_tmp2_s{step}")),
        );
        let res_tmp3 = builder.add(
            leak(format!("res_tmp2_s{step}")),
            res_tmp2,
            leak(format!("term_loadimm_s{step}")),
            term_loadimm,
            leak(format!("res_tmp3_s{step}")),
        );
        let res_tmp4 = builder.add(
            leak(format!("res_tmp3_s{step}")),
            res_tmp3,
            leak(format!("term_mov_s{step}")),
            term_mov,
            leak(format!("res_tmp4_s{step}")),
        );
        let res = builder.add(
            leak(format!("res_tmp4_s{step}")),
            res_tmp4,
            leak(format!("term_hold_s{step}")),
            term_hold,
            leak(format!("res_s{step}")),
        );

        let mut regs_next_calc: [Fr; REG_COUNT] = regs_old;
        for reg in 0..REG_COUNT {
            let old_label = reg_labels[step][reg];
            let old_val = regs_old[reg];

            let neg_old = builder.mul(
                old_label,
                old_val,
                "minus_one",
                Fr::from(-1),
                leak(format!("neg_r{reg}_s{step}")),
            );
            let diff = builder.add(
                leak(format!("res_s{step}")),
                res,
                leak(format!("neg_r{reg}_s{step}")),
                neg_old,
                leak(format!("diff_r{reg}_s{step}")),
            );
            let upd = builder.mul(
                dst_bits[reg].0,
                dst_bits[reg].1,
                leak(format!("diff_r{reg}_s{step}")),
                diff,
                leak(format!("upd_r{reg}_s{step}")),
            );

            let new_label = reg_labels[step + 1][reg];
            let new_val = builder.add(
                old_label,
                old_val,
                leak(format!("upd_r{reg}_s{step}")),
                upd,
                new_label,
            );
            regs_next_calc[reg] = new_val;
        }
        assert_eq!(
            regs_next_calc,
            trace.regs[step + 1],
            "register transition mismatch at step {step}"
        );

        let cond_sq = builder.mul(
            src0_val.0,
            src0_val.1,
            src0_val.0,
            src0_val.1,
            leak(format!("cond_sq_s{step}")),
        );
        let neg_cond = builder.mul(
            src0_val.0,
            src0_val.1,
            "minus_one",
            Fr::from(-1),
            leak(format!("neg_cond_s{step}")),
        );
        let cond_is_bool_poly = builder.add(
            leak(format!("cond_sq_s{step}")),
            cond_sq,
            leak(format!("neg_cond_s{step}")),
            neg_cond,
            leak(format!("cond_bool_poly_s{step}")),
        );
        let gated_cond_check = builder.mul(
            op_bits[3].0,
            op_bits[3].1,
            leak(format!("cond_bool_poly_s{step}")),
            cond_is_bool_poly,
            leak(format!("gated_cond_bool_s{step}")),
        );
        builder.assert_zero(leak(format!("gated_cond_bool_s{step}")), gated_cond_check);

        let do_jump_cjmp = builder.mul(
            op_bits[3].0,
            op_bits[3].1,
            src0_val.0,
            src0_val.1,
            leak(format!("do_jump_cjmp_s{step}")),
        );
        let do_jump = builder.add(
            leak(format!("do_jump_cjmp_s{step}")),
            do_jump_cjmp,
            op_bits[7].0,
            op_bits[7].1,
            leak(format!("do_jump_s{step}")),
        );
        let neg_do_jump = builder.mul(
            leak(format!("do_jump_s{step}")),
            do_jump,
            "minus_one",
            Fr::from(-1),
            leak(format!("neg_do_jump_s{step}")),
        );
        let one_minus_do_jump = builder.add(
            "one",
            Fr::from(1),
            leak(format!("neg_do_jump_s{step}")),
            neg_do_jump,
            leak(format!("one_minus_do_jump_s{step}")),
        );

        let mut pc_next_bits = [("", Fr::from(0)); PROG_LEN];
        for slot in 0..PROG_LEN {
            let normal_slot = (slot + PROG_LEN - 1) % PROG_LEN;
            let normal_bit_label = pc_labels[step][normal_slot];
            let normal_bit_val = pc_bits[normal_slot].1;

            let jump_term = builder.mul(
                leak(format!("do_jump_s{step}")),
                do_jump,
                dst_bits[slot].0,
                dst_bits[slot].1,
                leak(format!("pc_jump_term_s{step}_{slot}")),
            );
            let fallthrough_term = builder.mul(
                leak(format!("one_minus_do_jump_s{step}")),
                one_minus_do_jump,
                normal_bit_label,
                normal_bit_val,
                leak(format!("pc_fall_term_s{step}_{slot}")),
            );
            let next_label = pc_labels[step + 1][slot];
            let next_val = builder.add(
                leak(format!("pc_jump_term_s{step}_{slot}")),
                jump_term,
                leak(format!("pc_fall_term_s{step}_{slot}")),
                fallthrough_term,
                next_label,
            );
            pc_next_bits[slot] = (next_label, next_val);
            builder.boolean(next_label, next_val);
        }

        enforce_sum_one_4(
            &mut builder,
            &pc_next_bits,
            leak(format!("pc_next_sum_s{step}")),
            leak(format!("pc_next_sum_s{step}_tmp")),
        );

        let expected_next_pc_bits = one_hot4_with_labels(&pc_labels[step + 1], trace.pcs[step + 1]);
        for slot in 0..PROG_LEN {
            assert_eq!(
                pc_next_bits[slot].1, expected_next_pc_bits[slot].1,
                "pc transition mismatch at step {step}, slot {slot}"
            );
        }
    }

    let output_check_row = builder.circuit.len();
    let final_r2_label = reg_labels[STEPS][2];
    let final_r2_val = trace.regs[STEPS][2];
    builder.equal(final_r2_label, final_r2_val, out_pub_label, expected_r2_fr);

    while !builder.circuit.len().is_power_of_two() {
        builder.empty();
    }

    let n = builder.circuit.len();
    {
        let table = builder.circuit.get_mut_table();
        for _ in 0..n {
            table.insert(Fr::from(0), Fr::from(0), Fr::from(0));
        }
    }

    let mut witness = Vec::with_capacity(3 * n);
    witness.extend_from_slice(&builder.witness_a);
    witness.extend_from_slice(&builder.witness_b);
    witness.extend_from_slice(&builder.witness_c);

    assert_eq!(builder.witness_a.len(), n);
    assert_eq!(builder.witness_b.len(), n);
    assert_eq!(builder.witness_c.len(), n);
    assert_eq!(builder.circuit.table.len(), n);

    BuiltZkvm {
        program: *program,
        circuit: builder.circuit,
        witness,
        public_inputs: builder.public_inputs,
        n,
        output_check_row,
    }
}

fn src1_register_index(src1: i32) -> usize {
    let idx: usize = src1
        .try_into()
        .expect("src1 must be non-negative when used as register index");
    assert!(idx < REG_COUNT, "src1 register index out of range");
    idx
}

fn execute(program: &Program, x: Fr) -> ExecutionTrace {
    let mut regs = [x, Fr::from(1), Fr::from(0), Fr::from(0)];
    let mut pc = 0usize;

    let mut regs_trace = Vec::with_capacity(STEPS + 1);
    let mut pc_trace = Vec::with_capacity(STEPS + 1);
    regs_trace.push(regs);
    pc_trace.push(pc);

    for _ in 0..STEPS {
        let instr = program[pc];
        let fallthrough_pc = (pc + 1) % PROG_LEN;
        match instr.op {
            Op::Add => {
                let src1 = src1_register_index(instr.src1);
                regs[instr.dst] = regs[instr.src0] + regs[src1];
                pc = fallthrough_pc;
            }
            Op::Mul => {
                let src1 = src1_register_index(instr.src1);
                regs[instr.dst] = regs[instr.src0] * regs[src1];
                pc = fallthrough_pc;
            }
            Op::Nop => {
                pc = fallthrough_pc;
            }
            Op::Cjmp => {
                if regs[instr.src0] == Fr::from(1) {
                    pc = instr.dst;
                } else {
                    pc = fallthrough_pc;
                }
            }
            Op::IsZero => {
                regs[instr.dst] = if regs[instr.src0] == Fr::from(0) {
                    Fr::from(1)
                } else {
                    Fr::from(0)
                };
                pc = fallthrough_pc;
            }
            Op::LoadImm => {
                regs[instr.dst] = Fr::from(instr.src1);
                pc = fallthrough_pc;
            }
            Op::AssertEq => {
                let src1 = src1_register_index(instr.src1);
                assert_eq!(
                    regs[instr.src0], regs[src1],
                    "AssertEq failed at pc {pc}: r{} != r{}",
                    instr.src0, src1
                );
                pc = fallthrough_pc;
            }
            Op::Jmp => {
                pc = instr.dst;
            }
            Op::Mov => {
                regs[instr.dst] = regs[instr.src0];
                pc = fallthrough_pc;
            }
        }

        regs_trace.push(regs);
        pc_trace.push(pc);
    }

    ExecutionTrace {
        regs: regs_trace,
        pcs: pc_trace,
    }
}

fn make_reg_labels() -> Vec<[&'static str; REG_COUNT]> {
    (0..=STEPS)
        .map(|step| {
            [
                leak(format!("r0_s{step}")),
                leak(format!("r1_s{step}")),
                leak(format!("r2_s{step}")),
                leak(format!("r3_s{step}")),
            ]
        })
        .collect()
}

fn make_pc_labels() -> Vec<[&'static str; PROG_LEN]> {
    (0..=STEPS)
        .map(|step| {
            [
                leak(format!("pc0_s{step}")),
                leak(format!("pc1_s{step}")),
                leak(format!("pc2_s{step}")),
                leak(format!("pc3_s{step}")),
            ]
        })
        .collect()
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

type Bit4 = [(&'static str, Fr); 4];
type Bit9 = [(&'static str, Fr); 9];

fn one_hot4(step: usize, prefix: &str, index: usize) -> Bit4 {
    assert!(index < 4);
    let mut out: Bit4 = [("", Fr::from(0)); 4];
    for i in 0..4 {
        out[i] = (
            leak(format!("{prefix}_{i}_s{step}")),
            if i == index { Fr::from(1) } else { Fr::from(0) },
        );
    }
    out
}

fn one_hot4_with_labels(labels: &[&'static str; 4], index: usize) -> Bit4 {
    assert!(index < 4);
    let mut out: Bit4 = [("", Fr::from(0)); 4];
    for i in 0..4 {
        out[i] = (
            labels[i],
            if i == index { Fr::from(1) } else { Fr::from(0) },
        );
    }
    out
}

fn one_hot9(step: usize, prefix: &str, index: usize) -> Bit9 {
    assert!(index < 9);
    let mut out: Bit9 = [("", Fr::from(0)); 9];
    for i in 0..9 {
        out[i] = (
            leak(format!("{prefix}_{i}_s{step}")),
            if i == index { Fr::from(1) } else { Fr::from(0) },
        );
    }
    out
}

fn enforce_sum_one_4(
    builder: &mut PlonkBuilder,
    bits: &Bit4,
    sum_label: &'static str,
    tmp_label: &'static str,
) {
    let sum_tmp = builder.add(bits[0].0, bits[0].1, bits[1].0, bits[1].1, tmp_label);
    let sum_tmp2 = builder.add(
        tmp_label,
        sum_tmp,
        bits[2].0,
        bits[2].1,
        leak(format!("{sum_label}_tmp2")),
    );
    let sum = builder.add(
        leak(format!("{sum_label}_tmp2")),
        sum_tmp2,
        bits[3].0,
        bits[3].1,
        sum_label,
    );
    builder.const_i32_checked(sum_label, sum, 1);
}

fn enforce_sum_one_9(
    builder: &mut PlonkBuilder,
    bits: &Bit9,
    sum_label: &'static str,
    tmp_label: &'static str,
) {
    let sum_tmp = builder.add(bits[0].0, bits[0].1, bits[1].0, bits[1].1, tmp_label);
    let sum_tmp2 = builder.add(
        tmp_label,
        sum_tmp,
        bits[2].0,
        bits[2].1,
        leak(format!("{sum_label}_tmp2")),
    );
    let sum_tmp3 = builder.add(
        leak(format!("{sum_label}_tmp2")),
        sum_tmp2,
        bits[3].0,
        bits[3].1,
        leak(format!("{sum_label}_tmp3")),
    );
    let sum_tmp4 = builder.add(
        leak(format!("{sum_label}_tmp3")),
        sum_tmp3,
        bits[4].0,
        bits[4].1,
        leak(format!("{sum_label}_tmp4")),
    );
    let sum_tmp5 = builder.add(
        leak(format!("{sum_label}_tmp4")),
        sum_tmp4,
        bits[5].0,
        bits[5].1,
        leak(format!("{sum_label}_tmp5")),
    );
    let sum_tmp6 = builder.add(
        leak(format!("{sum_label}_tmp5")),
        sum_tmp5,
        bits[6].0,
        bits[6].1,
        leak(format!("{sum_label}_tmp6")),
    );
    let sum_tmp7 = builder.add(
        leak(format!("{sum_label}_tmp6")),
        sum_tmp6,
        bits[7].0,
        bits[7].1,
        leak(format!("{sum_label}_tmp7")),
    );
    let sum = builder.add(
        leak(format!("{sum_label}_tmp7")),
        sum_tmp7,
        bits[8].0,
        bits[8].1,
        sum_label,
    );
    builder.const_i32_checked(sum_label, sum, 1);
}

fn enforce_index_bits(
    builder: &mut PlonkBuilder,
    step: usize,
    name: &str,
    bits: &Bit4,
    index_wire: &'static str,
    index_val: Fr,
) {
    for bit in bits {
        builder.boolean(bit.0, bit.1);
    }

    enforce_sum_one_4(
        builder,
        bits,
        leak(format!("{name}_sum_s{step}")),
        leak(format!("{name}_sum_s{step}_tmp")),
    );

    let bit2_x2 = builder.mul(
        bits[2].0,
        bits[2].1,
        "two",
        Fr::from(2),
        leak(format!("{name}_bit2x2_s{step}")),
    );
    let bit3_x3 = builder.mul(
        bits[3].0,
        bits[3].1,
        "three",
        Fr::from(3),
        leak(format!("{name}_bit3x3_s{step}")),
    );
    let num_tmp = builder.add(
        bits[1].0,
        bits[1].1,
        leak(format!("{name}_bit2x2_s{step}")),
        bit2_x2,
        leak(format!("{name}_num_tmp_s{step}")),
    );
    let num = builder.add(
        leak(format!("{name}_num_tmp_s{step}")),
        num_tmp,
        leak(format!("{name}_bit3x3_s{step}")),
        bit3_x3,
        leak(format!("{name}_num_s{step}")),
    );
    builder.equal(
        leak(format!("{name}_num_s{step}")),
        num,
        index_wire,
        index_val,
    );
}

fn enforce_index_bits_gated(
    builder: &mut PlonkBuilder,
    step: usize,
    name: &str,
    bits: &Bit4,
    index_wire: &'static str,
    index_val: Fr,
    gate_wire: &'static str,
    gate_val: Fr,
) {
    for bit in bits {
        builder.boolean(bit.0, bit.1);
    }

    enforce_sum_one_4(
        builder,
        bits,
        leak(format!("{name}_sum_s{step}")),
        leak(format!("{name}_sum_s{step}_tmp")),
    );

    let bit2_x2 = builder.mul(
        bits[2].0,
        bits[2].1,
        "two",
        Fr::from(2),
        leak(format!("{name}_bit2x2_s{step}")),
    );
    let bit3_x3 = builder.mul(
        bits[3].0,
        bits[3].1,
        "three",
        Fr::from(3),
        leak(format!("{name}_bit3x3_s{step}")),
    );
    let num_tmp = builder.add(
        bits[1].0,
        bits[1].1,
        leak(format!("{name}_bit2x2_s{step}")),
        bit2_x2,
        leak(format!("{name}_num_tmp_s{step}")),
    );
    let num = builder.add(
        leak(format!("{name}_num_tmp_s{step}")),
        num_tmp,
        leak(format!("{name}_bit3x3_s{step}")),
        bit3_x3,
        leak(format!("{name}_num_s{step}")),
    );

    let neg_index = builder.mul(
        index_wire,
        index_val,
        "minus_one",
        Fr::from(-1),
        leak(format!("{name}_neg_index_s{step}")),
    );
    let diff = builder.add(
        leak(format!("{name}_num_s{step}")),
        num,
        leak(format!("{name}_neg_index_s{step}")),
        neg_index,
        leak(format!("{name}_idx_diff_s{step}")),
    );
    let gated_diff = builder.mul(
        gate_wire,
        gate_val,
        leak(format!("{name}_idx_diff_s{step}")),
        diff,
        leak(format!("{name}_gated_idx_diff_s{step}")),
    );
    builder.assert_zero(leak(format!("{name}_gated_idx_diff_s{step}")), gated_diff);
}

fn select_4(
    builder: &mut PlonkBuilder,
    step: usize,
    name: &str,
    bits: &Bit4,
    src_labels: &[&'static str; 4],
    src_values: &[Fr; 4],
) -> (&'static str, Fr) {
    let term0 = builder.mul(
        bits[0].0,
        bits[0].1,
        src_labels[0],
        src_values[0],
        leak(format!("{name}_term0_s{step}")),
    );
    let term1 = builder.mul(
        bits[1].0,
        bits[1].1,
        src_labels[1],
        src_values[1],
        leak(format!("{name}_term1_s{step}")),
    );
    let term2 = builder.mul(
        bits[2].0,
        bits[2].1,
        src_labels[2],
        src_values[2],
        leak(format!("{name}_term2_s{step}")),
    );
    let term3 = builder.mul(
        bits[3].0,
        bits[3].1,
        src_labels[3],
        src_values[3],
        leak(format!("{name}_term3_s{step}")),
    );

    let sum01 = builder.add(
        leak(format!("{name}_term0_s{step}")),
        term0,
        leak(format!("{name}_term1_s{step}")),
        term1,
        leak(format!("{name}_sum01_s{step}")),
    );
    let sum012 = builder.add(
        leak(format!("{name}_sum01_s{step}")),
        sum01,
        leak(format!("{name}_term2_s{step}")),
        term2,
        leak(format!("{name}_sum012_s{step}")),
    );
    let sum = builder.add(
        leak(format!("{name}_sum012_s{step}")),
        sum012,
        leak(format!("{name}_term3_s{step}")),
        term3,
        leak(format!("{name}_sum_s{step}")),
    );
    (leak(format!("{name}_sum_s{step}")), sum)
}

struct PlonkBuilder {
    circuit: Circuit<'static>,
    witness_a: Vec<Fr>,
    witness_b: Vec<Fr>,
    witness_c: Vec<Fr>,
    public_inputs: Vec<Fr>,
    wire_values: HashMap<&'static str, Fr>,
    unique: u64,
}

impl PlonkBuilder {
    fn new() -> Self {
        Self {
            circuit: Circuit::new(),
            witness_a: Vec::new(),
            witness_b: Vec::new(),
            witness_c: Vec::new(),
            public_inputs: Vec::new(),
            wire_values: HashMap::new(),
            unique: 0,
        }
    }

    fn fresh(&mut self, prefix: &str) -> &'static str {
        let label = leak(format!("{prefix}_{}", self.unique));
        self.unique += 1;
        label
    }

    fn record_wire(&mut self, label: &'static str, value: Fr) {
        if let Some(prev) = self.wire_values.get(label) {
            assert_eq!(*prev, value, "wire value mismatch for {label}");
        } else {
            self.wire_values.insert(label, value);
        }
    }

    fn push_row(
        &mut self,
        a_label: &'static str,
        op: Operation,
        b_label: &'static str,
        c_label: &'static str,
        a_val: Fr,
        b_val: Fr,
        c_val: Fr,
    ) {
        self.circuit.add_constraint(a_label, op, b_label, c_label);
        self.witness_a.push(a_val);
        self.witness_b.push(b_val);
        self.witness_c.push(c_val);
        self.record_wire(a_label, a_val);
        self.record_wire(b_label, b_val);
        self.record_wire(c_label, c_val);
    }

    fn public_input(&mut self, wire: &'static str, value: Fr) {
        let a = self.fresh("pi_a");
        let c = self.fresh("pi_c");
        self.push_row(
            a,
            Operation::PublicInput,
            wire,
            c,
            Fr::from(0),
            value,
            Fr::from(0),
        );
        self.public_inputs.push(value);
    }

    fn const_i32(&mut self, wire: &'static str, value: i32) {
        let a = self.fresh("const_a");
        let c = leak(value.to_string());
        self.push_row(
            a,
            Operation::Const,
            wire,
            c,
            Fr::from(0),
            Fr::from(value),
            Fr::from(0),
        );
    }

    fn const_i32_checked(&mut self, wire: &'static str, wire_value: Fr, expected: i32) {
        assert_eq!(
            wire_value,
            Fr::from(expected),
            "expected {wire} == {expected}"
        );
        self.const_i32(wire, expected);
    }

    fn empty(&mut self) {
        let a = self.fresh("pad_a");
        let b = self.fresh("pad_b");
        let c = self.fresh("pad_c");
        self.push_row(
            a,
            Operation::Empty,
            b,
            c,
            Fr::from(0),
            Fr::from(0),
            Fr::from(0),
        );
    }

    fn boolean(&mut self, bit: &'static str, bit_value: Fr) {
        self.push_row(
            bit,
            Operation::Mul,
            bit,
            bit,
            bit_value,
            bit_value,
            bit_value,
        );
    }

    fn add(
        &mut self,
        a_label: &'static str,
        a_val: Fr,
        b_label: &'static str,
        b_val: Fr,
        out_label: &'static str,
    ) -> Fr {
        let out_val = a_val + b_val;
        self.push_row(
            a_label,
            Operation::Add,
            b_label,
            out_label,
            a_val,
            b_val,
            out_val,
        );
        out_val
    }

    fn mul(
        &mut self,
        a_label: &'static str,
        a_val: Fr,
        b_label: &'static str,
        b_val: Fr,
        out_label: &'static str,
    ) -> Fr {
        let out_val = a_val * b_val;
        self.push_row(
            a_label,
            Operation::Mul,
            b_label,
            out_label,
            a_val,
            b_val,
            out_val,
        );
        out_val
    }

    fn equal(
        &mut self,
        lhs_label: &'static str,
        lhs_val: Fr,
        rhs_label: &'static str,
        rhs_val: Fr,
    ) {
        self.add(lhs_label, lhs_val, "zero", Fr::from(0), rhs_label);
        assert_eq!(lhs_val, rhs_val, "equality witness mismatch");
    }

    fn assert_zero(&mut self, wire_label: &'static str, wire_val: Fr) {
        self.equal(wire_label, wire_val, "zero", Fr::from(0));
    }
}
