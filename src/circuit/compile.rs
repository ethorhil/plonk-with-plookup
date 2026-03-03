use super::constraints::{
    encode_bits_n, enforce_index_bits, enforce_index_bits_gated, enforce_index_bits_n_gated,
    enforce_sum_one_n, one_hot4, one_hot_n, one_hot_n_with_labels, select_4, select_n, Bit, Bit4,
    BitN,
};
use super::labels::{leak, make_halt_labels, make_mem_labels, make_pc_labels, make_reg_labels};
use super::plonk_builder::PlonkBuilder;
use crate::vm::{
    execute, mem_address_index, op_is_jump, op_is_memory, op_uses_src1_register,
    op_writes_register, src1_register_index, usize_to_i32, validate_program, ExecutionTrace, Instr,
    Op, MEM_SIZE, OP_COUNT, REG_COUNT,
};
use crate::{BuiltZkvm, VmPublicIo};
use ark_ff::Field;
use ark_test_curves::bls12_381::Fr;

const LOOKUPS_ENABLED: bool = !cfg!(feature = "vm-legacy-no-lookups");
const TAG_OPCODE: i32 = 10_000;
const TAG_REG: i32 = 10_001;
const TAG_ADDR: i32 = 10_002;
const TAG_INSTR1_BASE: i32 = 20_000;
const TAG_INSTR2_BASE: i32 = 40_000;

pub(crate) enum StatementMode {
    LegacyExpectedR2 {
        expected_r2: i32,
    },
    V2 {
        public_x: i32,
        expected_r2: i32,
        must_halt: bool,
    },
}

#[derive(Clone)]
struct LookupTags {
    opcode: (&'static str, Fr),
    reg: (&'static str, Fr),
    addr: (&'static str, Fr),
    instr1_labels: Vec<&'static str>,
    instr1_values: Vec<Fr>,
    instr2_labels: Vec<&'static str>,
    instr2_values: Vec<Fr>,
}

pub(crate) fn build_zkvm_instance(
    program: &[Instr],
    x: i64,
    expected_r2: i32,
    max_steps: usize,
) -> BuiltZkvm {
    build_zkvm_instance_with_mode(
        program,
        x,
        max_steps,
        StatementMode::LegacyExpectedR2 { expected_r2 },
    )
}

pub(crate) fn build_zkvm_instance_v2(
    program: &[Instr],
    witness_x: i64,
    public: VmPublicIo,
    max_steps: usize,
) -> BuiltZkvm {
    build_zkvm_instance_with_mode(
        program,
        witness_x,
        max_steps,
        StatementMode::V2 {
            public_x: public.x,
            expected_r2: public.expected_r2,
            must_halt: public.must_halt,
        },
    )
}

fn build_zkvm_instance_with_mode(
    program: &[Instr],
    witness_x: i64,
    max_steps: usize,
    mode: StatementMode,
) -> BuiltZkvm {
    validate_program(program);
    let program_len = program.len();
    assert!(max_steps > 0, "max_steps must be positive");
    assert!(
        program_len <= i32::MAX as usize,
        "program length must fit into i32"
    );

    let witness_x_i32: i32 = witness_x
        .try_into()
        .expect("witness_x must fit in i32 for this toy VM");
    let witness_x_fr = Fr::from(witness_x_i32);
    let (public_x_i32, expected_r2_i32, must_halt) = match mode {
        StatementMode::LegacyExpectedR2 { expected_r2 } => (None, expected_r2, false),
        StatementMode::V2 {
            public_x,
            expected_r2,
            must_halt,
        } => (Some(public_x), expected_r2, must_halt),
    };
    let expected_r2_fr = Fr::from(expected_r2_i32);
    if let Some(public_x) = public_x_i32 {
        assert_eq!(
            witness_x_i32, public_x,
            "witness_x must equal public x in v2 statement mode"
        );
    }

    let trace = execute(program, witness_x_fr, max_steps);
    assert_eq!(trace.regs.len(), max_steps + 1);
    assert_eq!(trace.pcs.len(), max_steps + 1);
    assert_eq!(trace.mems.len(), max_steps + 1);
    assert_eq!(trace.halted.len(), max_steps + 1);
    if must_halt {
        assert_eq!(
            trace.halted[max_steps],
            Fr::from(1),
            "must_halt=true but execution did not halt within max_steps"
        );
    }

    let reg_labels = make_reg_labels(max_steps);
    let pc_labels = make_pc_labels(max_steps, program_len);
    let mem_labels = make_mem_labels(max_steps);
    let halt_labels = make_halt_labels(max_steps);

    let mut builder = PlonkBuilder::new();

    let max_index_const = usize::max(
        usize::max(program_len.saturating_sub(1), MEM_SIZE.saturating_sub(1)),
        OP_COUNT.saturating_sub(1),
    );
    let const_labels = add_constants(&mut builder, max_index_const);
    let lookup_tags = if LOOKUPS_ENABLED {
        Some(add_lookup_tags(&mut builder, program_len))
    } else {
        None
    };

    let program_public = add_program_public_inputs(&mut builder, program);
    let pi_r0_label: &'static str = "pi_r0";
    let out_pub_label: &'static str = "pi_out_r2";
    let pi_must_halt_label: &'static str = "pi_must_halt";
    if let Some(public_x) = public_x_i32 {
        builder.public_input(pi_r0_label, Fr::from(public_x));
    }
    builder.public_input(out_pub_label, expected_r2_fr);
    if public_x_i32.is_some() {
        builder.public_input(
            pi_must_halt_label,
            if must_halt { Fr::from(1) } else { Fr::from(0) },
        );
    }

    builder.const_i32(reg_labels[0][1], 1);
    builder.const_i32(reg_labels[0][2], 0);
    builder.const_i32(reg_labels[0][3], 0);
    builder.const_i32(halt_labels[0], 0);
    for addr in 0..MEM_SIZE {
        builder.const_i32(mem_labels[0][addr], 0);
    }

    for pc_slot in 0..program_len {
        builder.const_i32(pc_labels[0][pc_slot], if pc_slot == 0 { 1 } else { 0 });
    }

    for step in 0..max_steps {
        process_step(
            &mut builder,
            step,
            program,
            &trace,
            &program_public,
            &const_labels,
            &reg_labels,
            &pc_labels,
            &mem_labels,
            &halt_labels,
            lookup_tags.as_ref(),
        );
    }

    if let Some(public_x) = public_x_i32 {
        builder.equal(
            reg_labels[0][0],
            trace.regs[0][0],
            pi_r0_label,
            Fr::from(public_x),
        );
    }

    let output_check_row = builder.circuit.len();
    let final_r2_label = reg_labels[max_steps][2];
    let final_r2_val = trace.regs[max_steps][2];
    builder.equal(final_r2_label, final_r2_val, out_pub_label, expected_r2_fr);

    if public_x_i32.is_some() {
        let must_halt_value = if must_halt { Fr::from(1) } else { Fr::from(0) };
        builder.boolean(pi_must_halt_label, must_halt_value);
        let final_halted_label = halt_labels[max_steps];
        let final_halted_val = trace.halted[max_steps];
        let neg_final_halted_label = leak("neg_final_halted".to_string());
        let one_minus_final_halted_label = leak("one_minus_final_halted".to_string());
        let must_halt_gate_label = leak("must_halt_gate".to_string());
        let neg_final_halted = builder.mul(
            final_halted_label,
            final_halted_val,
            "minus_one",
            Fr::from(-1),
            neg_final_halted_label,
        );
        let one_minus_final_halted = builder.add(
            "one",
            Fr::from(1),
            neg_final_halted_label,
            neg_final_halted,
            one_minus_final_halted_label,
        );
        let must_halt_gate = builder.mul(
            pi_must_halt_label,
            must_halt_value,
            one_minus_final_halted_label,
            one_minus_final_halted,
            must_halt_gate_label,
        );
        builder.assert_zero(must_halt_gate_label, must_halt_gate);
    }

    while !builder.circuit.len().is_power_of_two() {
        builder.empty();
    }

    let n = builder.circuit.len();
    populate_lookup_table(&mut builder.circuit, program, n);

    let mut witness = Vec::with_capacity(3 * n);
    witness.extend_from_slice(&builder.witness_a);
    witness.extend_from_slice(&builder.witness_b);
    witness.extend_from_slice(&builder.witness_c);

    assert_eq!(builder.witness_a.len(), n);
    assert_eq!(builder.witness_b.len(), n);
    assert_eq!(builder.witness_c.len(), n);
    assert_eq!(builder.circuit.table.len(), n);

    BuiltZkvm {
        program: program.to_vec(),
        circuit: builder.circuit,
        witness,
        public_inputs: builder.public_inputs,
        n,
        output_check_row,
    }
}

fn process_step(
    builder: &mut PlonkBuilder,
    step: usize,
    program: &[Instr],
    trace: &ExecutionTrace,
    program_public: &ProgramPublicInputs,
    const_labels: &[&'static str],
    reg_labels: &[[&'static str; REG_COUNT]],
    pc_labels: &[Vec<&'static str>],
    mem_labels: &[[&'static str; MEM_SIZE]],
    halt_labels: &[&'static str],
    lookup_tags: Option<&LookupTags>,
) {
    let regs_old = trace.regs[step];
    let regs_next_expected = trace.regs[step + 1];
    let mem_old = trace.mems[step];
    let mem_next_expected = trace.mems[step + 1];
    let halted_old = trace.halted[step];
    let halted_next_expected = trace.halted[step + 1];
    let pc_idx = trace.pcs[step];
    let pc_next_expected = trace.pcs[step + 1];
    let instr = program[pc_idx];

    let halted_old_label = halt_labels[step];
    builder.boolean(halted_old_label, halted_old);
    let neg_halted_old = builder.mul(
        halted_old_label,
        halted_old,
        "minus_one",
        Fr::from(-1),
        leak(format!("neg_halted_s{step}")),
    );
    let active = (
        leak(format!("active_s{step}")),
        builder.add(
            "one",
            Fr::from(1),
            leak(format!("neg_halted_s{step}")),
            neg_halted_old,
            leak(format!("active_s{step}")),
        ),
    );
    builder.boolean(active.0, active.1);

    let decoded = constrain_fetch_decode(
        builder,
        step,
        instr,
        regs_old,
        active,
        pc_idx,
        program.len(),
        program_public,
        const_labels,
        &pc_labels[step],
        lookup_tags,
    );
    let operands = select_operands(
        builder,
        step,
        &decoded,
        reg_labels[step],
        regs_old,
        mem_labels[step],
        mem_old,
        const_labels,
        lookup_tags,
    );
    let computation = compose_results_and_checks(builder, step, &decoded, operands, active);

    apply_register_transition(
        builder,
        step,
        reg_labels[step],
        reg_labels[step + 1],
        regs_old,
        regs_next_expected,
        computation.res,
        decoded.write_enable,
        &decoded.dst_bits,
    );
    apply_memory_transition(
        builder,
        step,
        mem_labels[step],
        mem_labels[step + 1],
        mem_old,
        mem_next_expected,
        computation.src1_reg_val,
        decoded.store_enable,
        &decoded.addr_bits,
    );
    apply_pc_transition(
        builder,
        step,
        program.len(),
        &decoded.pc_bits,
        &decoded.dst_pc_bits,
        computation.do_jump_raw,
        computation.one_minus_do_jump_raw,
        active,
        (halted_old_label, halted_old),
        decoded.flags.halt,
        &pc_labels[step + 1],
        pc_next_expected,
    );

    let halt_trigger = builder.mul(
        active.0,
        active.1,
        decoded.flags.halt.0,
        decoded.flags.halt.1,
        leak(format!("halt_trigger_s{step}")),
    );
    let halted_next = builder.add(
        halted_old_label,
        halted_old,
        leak(format!("halt_trigger_s{step}")),
        halt_trigger,
        halt_labels[step + 1],
    );
    builder.boolean(halt_labels[step + 1], halted_next);
    assert_eq!(
        halted_next, halted_next_expected,
        "halt transition mismatch at step {step}"
    );
}

fn add_constants(builder: &mut PlonkBuilder, max_index_const: usize) -> Vec<&'static str> {
    let mut const_labels = Vec::with_capacity(max_index_const + 1);
    for value in 0..=max_index_const {
        let label = match value {
            0 => "zero",
            1 => "one",
            2 => "two",
            3 => "three",
            4 => "four",
            5 => "five",
            6 => "six",
            7 => "seven",
            8 => "eight",
            _ => leak(format!("const_{value}")),
        };
        builder.const_i32(label, value as i32);
        const_labels.push(label);
    }
    builder.const_i32("minus_one", -1);
    const_labels
}

fn add_lookup_tags(builder: &mut PlonkBuilder, program_len: usize) -> LookupTags {
    let opcode_label = "lookup_tag_opcode";
    let reg_label = "lookup_tag_reg";
    let addr_label = "lookup_tag_addr";
    builder.const_i32(opcode_label, TAG_OPCODE);
    builder.const_i32(reg_label, TAG_REG);
    builder.const_i32(addr_label, TAG_ADDR);

    let mut instr1_labels = Vec::with_capacity(program_len);
    let mut instr1_values = Vec::with_capacity(program_len);
    let mut instr2_labels = Vec::with_capacity(program_len);
    let mut instr2_values = Vec::with_capacity(program_len);

    for pc in 0..program_len {
        let tag1 = tag_with_pc(TAG_INSTR1_BASE, pc);
        let tag2 = tag_with_pc(TAG_INSTR2_BASE, pc);
        let label1 = leak(format!("lookup_tag_instr1_{pc}"));
        let label2 = leak(format!("lookup_tag_instr2_{pc}"));
        builder.const_i32(label1, tag1);
        builder.const_i32(label2, tag2);
        instr1_labels.push(label1);
        instr1_values.push(Fr::from(tag1));
        instr2_labels.push(label2);
        instr2_values.push(Fr::from(tag2));
    }

    LookupTags {
        opcode: (opcode_label, Fr::from(TAG_OPCODE)),
        reg: (reg_label, Fr::from(TAG_REG)),
        addr: (addr_label, Fr::from(TAG_ADDR)),
        instr1_labels,
        instr1_values,
        instr2_labels,
        instr2_values,
    }
}

fn tag_with_pc(base: i32, pc: usize) -> i32 {
    let pc_i32 = usize_to_i32(pc, "program counter must fit i32");
    base.checked_add(pc_i32).expect("lookup tag overflow")
}

fn populate_lookup_table(
    circuit: &mut plonk_with_plookup::circuit::Circuit<'static>,
    program: &[Instr],
    n: usize,
) {
    let table = circuit.get_mut_table();
    if LOOKUPS_ENABLED {
        for opcode in 0..OP_COUNT {
            table.insert(
                Fr::from(TAG_OPCODE),
                Fr::from(usize_to_i32(opcode, "opcode index must fit i32")),
                Fr::from(0),
            );
        }
        for register in 0..REG_COUNT {
            table.insert(
                Fr::from(TAG_REG),
                Fr::from(usize_to_i32(register, "register index must fit i32")),
                Fr::from(0),
            );
        }
        for addr in 0..MEM_SIZE {
            table.insert(
                Fr::from(TAG_ADDR),
                Fr::from(usize_to_i32(addr, "address index must fit i32")),
                Fr::from(0),
            );
        }

        for (pc, instr) in program.iter().copied().enumerate() {
            let dst_i32 = usize_to_i32(instr.dst, "dst must fit i32");
            let src0_i32 = usize_to_i32(instr.src0, "src0 must fit i32");
            let pack_dst_src0 = dst_i32
                .checked_add(
                    usize_to_i32(REG_COUNT, "REG_COUNT must fit i32")
                        .checked_mul(src0_i32)
                        .expect("pack multiplication overflow"),
                )
                .expect("pack addition overflow");
            table.insert(
                Fr::from(tag_with_pc(TAG_INSTR1_BASE, pc)),
                Fr::from(instr.op.code()),
                Fr::from(pack_dst_src0),
            );
            table.insert(
                Fr::from(tag_with_pc(TAG_INSTR2_BASE, pc)),
                Fr::from(pack_dst_src0),
                Fr::from(instr.src1),
            );
        }

        let neutral = (Fr::from(TAG_OPCODE), Fr::from(0), Fr::from(0));
        assert!(
            table.len() <= n,
            "lookup table has more rows ({}) than circuit size ({n})",
            table.len()
        );
        while table.len() < n {
            table.insert(neutral.0, neutral.1, neutral.2);
        }
    } else {
        while table.len() < n {
            table.insert(Fr::from(0), Fr::from(0), Fr::from(0));
        }
    }

    assert_eq!(table.len(), n);
}

fn blend_lookup_query_with_gate(
    builder: &mut PlonkBuilder,
    step: usize,
    prefix: &str,
    real: Bit,
    gate: Bit,
    neutral: Bit,
) -> Bit {
    let gated_real = builder.mul(
        gate.0,
        gate.1,
        real.0,
        real.1,
        leak(format!("{prefix}_gated_real_s{step}")),
    );
    let neg_gate = builder.mul(
        gate.0,
        gate.1,
        "minus_one",
        Fr::from(-1),
        leak(format!("{prefix}_neg_gate_s{step}")),
    );
    let one_minus_gate = builder.add(
        "one",
        Fr::from(1),
        leak(format!("{prefix}_neg_gate_s{step}")),
        neg_gate,
        leak(format!("{prefix}_one_minus_gate_s{step}")),
    );
    let neutral_term = builder.mul(
        leak(format!("{prefix}_one_minus_gate_s{step}")),
        one_minus_gate,
        neutral.0,
        neutral.1,
        leak(format!("{prefix}_neutral_term_s{step}")),
    );
    let blended = builder.add(
        leak(format!("{prefix}_gated_real_s{step}")),
        gated_real,
        leak(format!("{prefix}_neutral_term_s{step}")),
        neutral_term,
        leak(format!("{prefix}_blended_s{step}")),
    );
    (leak(format!("{prefix}_blended_s{step}")), blended)
}

#[derive(Default)]
struct ProgramPublicInputs {
    op_labels: Vec<&'static str>,
    dst_labels: Vec<&'static str>,
    src0_labels: Vec<&'static str>,
    src1_labels: Vec<&'static str>,
    op_values: Vec<Fr>,
    dst_values: Vec<Fr>,
    src0_values: Vec<Fr>,
    src1_values: Vec<Fr>,
}

fn add_program_public_inputs(builder: &mut PlonkBuilder, program: &[Instr]) -> ProgramPublicInputs {
    let mut out = ProgramPublicInputs::default();
    out.op_labels.reserve(program.len());
    out.dst_labels.reserve(program.len());
    out.src0_labels.reserve(program.len());
    out.src1_labels.reserve(program.len());
    out.op_values.reserve(program.len());
    out.dst_values.reserve(program.len());
    out.src0_values.reserve(program.len());
    out.src1_values.reserve(program.len());

    for (slot, instr) in program.iter().copied().enumerate() {
        let op_label = leak(format!("prog_op_{slot}"));
        let dst_label = leak(format!("prog_dst_{slot}"));
        let src0_label = leak(format!("prog_src0_{slot}"));
        let src1_label = leak(format!("prog_src1_{slot}"));

        let op_val = Fr::from(instr.op.code());
        let dst_val = Fr::from(usize_to_i32(instr.dst, "dst must fit i32"));
        let src0_val = Fr::from(usize_to_i32(instr.src0, "src0 must fit i32"));
        let src1_val = Fr::from(instr.src1);

        builder.public_input(op_label, op_val);
        builder.public_input(dst_label, dst_val);
        builder.public_input(src0_label, src0_val);
        builder.public_input(src1_label, src1_val);

        out.op_labels.push(op_label);
        out.dst_labels.push(dst_label);
        out.src0_labels.push(src0_label);
        out.src1_labels.push(src1_label);
        out.op_values.push(op_val);
        out.dst_values.push(dst_val);
        out.src0_values.push(src0_val);
        out.src1_values.push(src1_val);
    }

    out
}

#[derive(Clone, Copy)]
struct OpFlags {
    add: Bit,
    mul: Bit,
    cjmp: Bit,
    iszero: Bit,
    loadimm: Bit,
    asserteq: Bit,
    jmp: Bit,
    mov: Bit,
    loadm: Bit,
    storem: Bit,
    halt: Bit,
}

impl OpFlags {
    fn from_bits(bits: &BitN) -> Self {
        assert_eq!(bits.len(), OP_COUNT, "opcode bit vector size mismatch");
        Self {
            add: bits[Op::Add as usize],
            mul: bits[Op::Mul as usize],
            cjmp: bits[Op::Cjmp as usize],
            iszero: bits[Op::IsZero as usize],
            loadimm: bits[Op::LoadImm as usize],
            asserteq: bits[Op::AssertEq as usize],
            jmp: bits[Op::Jmp as usize],
            mov: bits[Op::Mov as usize],
            loadm: bits[Op::LoadM as usize],
            storem: bits[Op::StoreM as usize],
            halt: bits[Op::Halt as usize],
        }
    }
}

struct DecodedStep {
    pc_bits: BitN,
    fetched_src1: Bit,
    dst_bits: Bit4,
    src0_bits: Bit4,
    src1_bits: Bit4,
    dst_pc_bits: BitN,
    addr_bits: BitN,
    write_enable: Bit,
    mem_op: Bit,
    store_enable: Bit,
    flags: OpFlags,
}

fn constrain_fetch_decode(
    builder: &mut PlonkBuilder,
    step: usize,
    instr: Instr,
    regs_old: [Fr; REG_COUNT],
    active: Bit,
    pc_idx: usize,
    program_len: usize,
    program_public: &ProgramPublicInputs,
    const_labels: &[&'static str],
    pc_labels_step: &[&'static str],
    lookup_tags: Option<&LookupTags>,
) -> DecodedStep {
    let pc_bits = one_hot_n_with_labels(pc_labels_step, pc_idx);
    enforce_sum_one_n(
        builder,
        &pc_bits,
        leak(format!("pc_sum_s{step}")),
        leak(format!("pc_sum_s{step}_tmp")),
    );
    for bit in &pc_bits {
        builder.boolean(bit.0, bit.1);
    }

    let fetched_op = select_n(
        builder,
        step,
        "fetch_op",
        &pc_bits,
        &program_public.op_labels,
        &program_public.op_values,
    );
    let fetched_dst = select_n(
        builder,
        step,
        "fetch_dst",
        &pc_bits,
        &program_public.dst_labels,
        &program_public.dst_values,
    );
    let fetched_src0 = select_n(
        builder,
        step,
        "fetch_src0",
        &pc_bits,
        &program_public.src0_labels,
        &program_public.src0_values,
    );
    let fetched_src1 = select_n(
        builder,
        step,
        "fetch_src1",
        &pc_bits,
        &program_public.src1_labels,
        &program_public.src1_values,
    );

    let op_bits = one_hot_n(step, "op", instr.op.code() as usize, OP_COUNT);
    for bit in &op_bits {
        builder.boolean(bit.0, bit.1);
    }
    enforce_sum_one_n(
        builder,
        &op_bits,
        leak(format!("op_sum_s{step}")),
        leak(format!("op_sum_s{step}_tmp")),
    );
    let (op_num_label, op_num) = encode_bits_n(
        builder,
        step,
        "op",
        &op_bits,
        const_labels,
        leak(format!("op_num_s{step}")),
    );
    builder.equal(op_num_label, op_num, fetched_op.0, fetched_op.1);
    let flags = OpFlags::from_bits(&op_bits);

    let dst_reg_index = if op_writes_register(instr.op) {
        instr.dst
    } else {
        0
    };
    let jump_target_index = if op_is_jump(instr.op) { instr.dst } else { 0 };
    let addr_index = if op_is_memory(instr.op) && active.1 == Fr::from(1) {
        mem_address_index(regs_old[instr.src0])
    } else {
        0
    };

    let dst_bits = one_hot4(step, "dst", dst_reg_index);
    let src0_bits = one_hot4(step, "src0", instr.src0);
    let src1_bits = one_hot4(
        step,
        "src1",
        if op_uses_src1_register(instr.op) {
            src1_register_index(instr.src1)
        } else {
            0
        },
    );
    let dst_pc_bits = one_hot_n(step, "dstpc", jump_target_index, program_len);
    let addr_bits = one_hot_n(step, "addr", addr_index, MEM_SIZE);

    let write_tmp1_label = leak(format!("write_tmp1_s{step}"));
    let write_tmp2_label = leak(format!("write_tmp2_s{step}"));
    let write_tmp3_label = leak(format!("write_tmp3_s{step}"));
    let write_tmp4_label = leak(format!("write_tmp4_s{step}"));
    let write_enable_raw_label = leak(format!("write_enable_raw_s{step}"));
    let write_enable_label = leak(format!("write_enable_s{step}"));
    let write_tmp1 = builder.add(
        flags.add.0,
        flags.add.1,
        flags.mul.0,
        flags.mul.1,
        write_tmp1_label,
    );
    let write_tmp2 = builder.add(
        flags.iszero.0,
        flags.iszero.1,
        flags.loadimm.0,
        flags.loadimm.1,
        write_tmp2_label,
    );
    let write_tmp3 = builder.add(
        write_tmp1_label,
        write_tmp1,
        write_tmp2_label,
        write_tmp2,
        write_tmp3_label,
    );
    let write_tmp4 = builder.add(
        write_tmp3_label,
        write_tmp3,
        flags.mov.0,
        flags.mov.1,
        write_tmp4_label,
    );
    let write_enable_raw = builder.add(
        write_tmp4_label,
        write_tmp4,
        flags.loadm.0,
        flags.loadm.1,
        write_enable_raw_label,
    );
    let write_enable = builder.mul(
        active.0,
        active.1,
        write_enable_raw_label,
        write_enable_raw,
        write_enable_label,
    );
    builder.boolean(write_enable_label, write_enable);

    let jump_enable_raw_label = leak(format!("jump_enable_raw_s{step}"));
    let jump_enable_label = leak(format!("jump_enable_s{step}"));
    let jump_enable_raw = builder.add(
        flags.cjmp.0,
        flags.cjmp.1,
        flags.jmp.0,
        flags.jmp.1,
        jump_enable_raw_label,
    );
    let jump_enable = builder.mul(
        active.0,
        active.1,
        jump_enable_raw_label,
        jump_enable_raw,
        jump_enable_label,
    );
    builder.boolean(jump_enable_label, jump_enable);

    let mem_op_raw_label = leak(format!("mem_op_raw_s{step}"));
    let mem_op_label = leak(format!("mem_op_s{step}"));
    let mem_op_raw = builder.add(
        flags.loadm.0,
        flags.loadm.1,
        flags.storem.0,
        flags.storem.1,
        mem_op_raw_label,
    );
    let mem_op = builder.mul(
        active.0,
        active.1,
        mem_op_raw_label,
        mem_op_raw,
        mem_op_label,
    );
    builder.boolean(mem_op_label, mem_op);

    let store_enable_label = leak(format!("store_enable_s{step}"));
    let store_enable = builder.mul(
        active.0,
        active.1,
        flags.storem.0,
        flags.storem.1,
        store_enable_label,
    );
    builder.boolean(store_enable_label, store_enable);

    enforce_index_bits_gated(
        builder,
        step,
        "dst",
        &dst_bits,
        fetched_dst.0,
        fetched_dst.1,
        write_enable_label,
        write_enable,
    );
    enforce_index_bits(
        builder,
        step,
        "src0",
        &src0_bits,
        fetched_src0.0,
        fetched_src0.1,
    );
    let src1_reg_use_tmp_label = leak(format!("src1_reg_use_tmp_s{step}"));
    let src1_reg_use_tmp2_label = leak(format!("src1_reg_use_tmp2_s{step}"));
    let src1_reg_use_raw_label = leak(format!("src1_reg_use_raw_s{step}"));
    let src1_reg_use_label = leak(format!("src1_reg_use_s{step}"));
    let src1_reg_use_tmp = builder.add(
        flags.add.0,
        flags.add.1,
        flags.mul.0,
        flags.mul.1,
        src1_reg_use_tmp_label,
    );
    let src1_reg_use_tmp2 = builder.add(
        src1_reg_use_tmp_label,
        src1_reg_use_tmp,
        flags.asserteq.0,
        flags.asserteq.1,
        src1_reg_use_tmp2_label,
    );
    let src1_reg_use_raw = builder.add(
        src1_reg_use_tmp2_label,
        src1_reg_use_tmp2,
        flags.storem.0,
        flags.storem.1,
        src1_reg_use_raw_label,
    );
    let src1_reg_use = builder.mul(
        active.0,
        active.1,
        src1_reg_use_raw_label,
        src1_reg_use_raw,
        src1_reg_use_label,
    );
    enforce_index_bits_gated(
        builder,
        step,
        "src1",
        &src1_bits,
        fetched_src1.0,
        fetched_src1.1,
        src1_reg_use_label,
        src1_reg_use,
    );
    enforce_index_bits_n_gated(
        builder,
        step,
        "dstpc",
        &dst_pc_bits,
        fetched_dst.0,
        fetched_dst.1,
        jump_enable_label,
        jump_enable,
        const_labels,
    );

    if let Some(tags) = lookup_tags {
        builder.lookup_empty(
            tags.opcode.0,
            tags.opcode.1,
            fetched_op.0,
            fetched_op.1,
            "zero",
            Fr::from(0),
        );

        builder.lookup_empty(
            tags.reg.0,
            tags.reg.1,
            fetched_src0.0,
            fetched_src0.1,
            "zero",
            Fr::from(0),
        );

        let blended_dst = blend_lookup_query_with_gate(
            builder,
            step,
            "dst_lookup",
            fetched_dst,
            (write_enable_label, write_enable),
            ("zero", Fr::from(0)),
        );
        builder.lookup_empty(
            tags.reg.0,
            tags.reg.1,
            blended_dst.0,
            blended_dst.1,
            "zero",
            Fr::from(0),
        );

        let blended_src1 = blend_lookup_query_with_gate(
            builder,
            step,
            "src1_lookup",
            fetched_src1,
            (src1_reg_use_label, src1_reg_use),
            ("zero", Fr::from(0)),
        );
        builder.lookup_empty(
            tags.reg.0,
            tags.reg.1,
            blended_src1.0,
            blended_src1.1,
            "zero",
            Fr::from(0),
        );

        let instr1_tag = select_n(
            builder,
            step,
            "lookup_instr1_tag",
            &pc_bits,
            &tags.instr1_labels,
            &tags.instr1_values,
        );
        let instr2_tag = select_n(
            builder,
            step,
            "lookup_instr2_tag",
            &pc_bits,
            &tags.instr2_labels,
            &tags.instr2_values,
        );
        let src0_x_reg_count = builder.mul(
            fetched_src0.0,
            fetched_src0.1,
            "four",
            Fr::from(usize_to_i32(REG_COUNT, "REG_COUNT must fit i32")),
            leak(format!("lookup_src0_x_reg_count_s{step}")),
        );
        let pack_dst_src0 = builder.add(
            fetched_dst.0,
            fetched_dst.1,
            leak(format!("lookup_src0_x_reg_count_s{step}")),
            src0_x_reg_count,
            leak(format!("lookup_pack_dst_src0_s{step}")),
        );
        builder.lookup_empty(
            instr1_tag.0,
            instr1_tag.1,
            fetched_op.0,
            fetched_op.1,
            leak(format!("lookup_pack_dst_src0_s{step}")),
            pack_dst_src0,
        );
        builder.lookup_empty(
            instr2_tag.0,
            instr2_tag.1,
            leak(format!("lookup_pack_dst_src0_s{step}")),
            pack_dst_src0,
            fetched_src1.0,
            fetched_src1.1,
        );
    }

    DecodedStep {
        pc_bits,
        fetched_src1,
        dst_bits,
        src0_bits,
        src1_bits,
        dst_pc_bits,
        addr_bits,
        write_enable: (write_enable_label, write_enable),
        mem_op: (mem_op_label, mem_op),
        store_enable: (store_enable_label, store_enable),
        flags,
    }
}

#[derive(Clone, Copy)]
struct SelectedOperands {
    src0_val: Bit,
    src1_reg_val: Bit,
    mem_read_val: Bit,
}

fn select_operands(
    builder: &mut PlonkBuilder,
    step: usize,
    decoded: &DecodedStep,
    reg_labels_step: [&'static str; REG_COUNT],
    regs_old: [Fr; REG_COUNT],
    mem_labels_step: [&'static str; MEM_SIZE],
    mem_old: [Fr; MEM_SIZE],
    const_labels: &[&'static str],
    lookup_tags: Option<&LookupTags>,
) -> SelectedOperands {
    let src0_val = select_4(
        builder,
        step,
        "sel_src0",
        &decoded.src0_bits,
        &reg_labels_step,
        &regs_old,
    );
    let src1_reg_val = select_4(
        builder,
        step,
        "sel_src1",
        &decoded.src1_bits,
        &reg_labels_step,
        &regs_old,
    );
    enforce_index_bits_n_gated(
        builder,
        step,
        "addr_from_src0",
        &decoded.addr_bits,
        src0_val.0,
        src0_val.1,
        decoded.mem_op.0,
        decoded.mem_op.1,
        const_labels,
    );
    if let Some(tags) = lookup_tags {
        let blended_addr = blend_lookup_query_with_gate(
            builder,
            step,
            "addr_lookup",
            src0_val,
            decoded.mem_op,
            ("zero", Fr::from(0)),
        );
        builder.lookup_empty(
            tags.addr.0,
            tags.addr.1,
            blended_addr.0,
            blended_addr.1,
            "zero",
            Fr::from(0),
        );
    }

    let mem_src_labels = mem_labels_step.to_vec();
    let mem_src_values = mem_old.to_vec();
    let mem_read_val = select_n(
        builder,
        step,
        "sel_mem",
        &decoded.addr_bits,
        &mem_src_labels,
        &mem_src_values,
    );

    SelectedOperands {
        src0_val,
        src1_reg_val,
        mem_read_val,
    }
}

#[derive(Clone, Copy)]
struct StepComputation {
    res: Bit,
    src1_reg_val: Bit,
    do_jump_raw: Bit,
    one_minus_do_jump_raw: Bit,
}

fn compose_results_and_checks(
    builder: &mut PlonkBuilder,
    step: usize,
    decoded: &DecodedStep,
    operands: SelectedOperands,
    active: Bit,
) -> StepComputation {
    let iszero_z_label = leak(format!("iszero_z_s{step}"));
    let iszero_z_val = if operands.src0_val.1 == Fr::from(0) {
        Fr::from(1)
    } else {
        Fr::from(0)
    };
    let iszero_inv_label = leak(format!("iszero_inv_s{step}"));
    let iszero_inv_val = if operands.src0_val.1 == Fr::from(0) {
        Fr::from(0)
    } else {
        operands.src0_val.1.inverse().unwrap()
    };
    builder.boolean(iszero_z_label, iszero_z_val);
    builder.mul(
        operands.src0_val.0,
        operands.src0_val.1,
        iszero_z_label,
        iszero_z_val,
        "zero",
    );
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
        operands.src0_val.0,
        operands.src0_val.1,
        iszero_inv_label,
        iszero_inv_val,
        leak(format!("one_minus_iszero_z_s{step}")),
    );
    builder.record_wire(iszero_inv_label, iszero_inv_val);

    let add_res = builder.add(
        operands.src0_val.0,
        operands.src0_val.1,
        operands.src1_reg_val.0,
        operands.src1_reg_val.1,
        leak(format!("add_res_s{step}")),
    );
    let mul_res = builder.mul(
        operands.src0_val.0,
        operands.src0_val.1,
        operands.src1_reg_val.0,
        operands.src1_reg_val.1,
        leak(format!("mul_res_s{step}")),
    );
    let neg_src1_assert = builder.mul(
        operands.src1_reg_val.0,
        operands.src1_reg_val.1,
        "minus_one",
        Fr::from(-1),
        leak(format!("neg_src1_assert_s{step}")),
    );
    let assert_diff = builder.add(
        operands.src0_val.0,
        operands.src0_val.1,
        leak(format!("neg_src1_assert_s{step}")),
        neg_src1_assert,
        leak(format!("assert_diff_s{step}")),
    );
    let asserteq_gate = builder.mul(
        active.0,
        active.1,
        decoded.flags.asserteq.0,
        decoded.flags.asserteq.1,
        leak(format!("asserteq_gate_s{step}")),
    );
    let gated_assert_diff = builder.mul(
        leak(format!("asserteq_gate_s{step}")),
        asserteq_gate,
        leak(format!("assert_diff_s{step}")),
        assert_diff,
        leak(format!("gated_assert_diff_s{step}")),
    );
    builder.assert_zero(
        leak(format!("gated_assert_diff_s{step}")),
        gated_assert_diff,
    );

    let term_add = builder.mul(
        decoded.flags.add.0,
        decoded.flags.add.1,
        leak(format!("add_res_s{step}")),
        add_res,
        leak(format!("term_add_s{step}")),
    );
    let term_mul = builder.mul(
        decoded.flags.mul.0,
        decoded.flags.mul.1,
        leak(format!("mul_res_s{step}")),
        mul_res,
        leak(format!("term_mul_s{step}")),
    );
    let term_iszero = builder.mul(
        decoded.flags.iszero.0,
        decoded.flags.iszero.1,
        iszero_z_label,
        iszero_z_val,
        leak(format!("term_iszero_s{step}")),
    );
    let term_loadimm = builder.mul(
        decoded.flags.loadimm.0,
        decoded.flags.loadimm.1,
        decoded.fetched_src1.0,
        decoded.fetched_src1.1,
        leak(format!("term_loadimm_s{step}")),
    );
    let term_mov = builder.mul(
        decoded.flags.mov.0,
        decoded.flags.mov.1,
        operands.src0_val.0,
        operands.src0_val.1,
        leak(format!("term_mov_s{step}")),
    );
    let term_loadm = builder.mul(
        decoded.flags.loadm.0,
        decoded.flags.loadm.1,
        operands.mem_read_val.0,
        operands.mem_read_val.1,
        leak(format!("term_loadm_s{step}")),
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
        leak(format!("term_loadm_s{step}")),
        term_loadm,
        leak(format!("res_s{step}")),
    );

    let cond_sq = builder.mul(
        operands.src0_val.0,
        operands.src0_val.1,
        operands.src0_val.0,
        operands.src0_val.1,
        leak(format!("cond_sq_s{step}")),
    );
    let neg_cond = builder.mul(
        operands.src0_val.0,
        operands.src0_val.1,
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
    let cjmp_gate = builder.mul(
        active.0,
        active.1,
        decoded.flags.cjmp.0,
        decoded.flags.cjmp.1,
        leak(format!("cjmp_gate_s{step}")),
    );
    let gated_cond_check = builder.mul(
        leak(format!("cjmp_gate_s{step}")),
        cjmp_gate,
        leak(format!("cond_bool_poly_s{step}")),
        cond_is_bool_poly,
        leak(format!("gated_cond_bool_s{step}")),
    );
    builder.assert_zero(leak(format!("gated_cond_bool_s{step}")), gated_cond_check);

    let do_jump_cjmp = builder.mul(
        decoded.flags.cjmp.0,
        decoded.flags.cjmp.1,
        operands.src0_val.0,
        operands.src0_val.1,
        leak(format!("do_jump_cjmp_s{step}")),
    );
    let do_jump_raw = builder.add(
        leak(format!("do_jump_cjmp_s{step}")),
        do_jump_cjmp,
        decoded.flags.jmp.0,
        decoded.flags.jmp.1,
        leak(format!("do_jump_raw_s{step}")),
    );
    let neg_do_jump = builder.mul(
        leak(format!("do_jump_raw_s{step}")),
        do_jump_raw,
        "minus_one",
        Fr::from(-1),
        leak(format!("neg_do_jump_raw_s{step}")),
    );
    let one_minus_do_jump_raw = builder.add(
        "one",
        Fr::from(1),
        leak(format!("neg_do_jump_raw_s{step}")),
        neg_do_jump,
        leak(format!("one_minus_do_jump_raw_s{step}")),
    );

    StepComputation {
        res: (leak(format!("res_s{step}")), res),
        src1_reg_val: operands.src1_reg_val,
        do_jump_raw: (leak(format!("do_jump_raw_s{step}")), do_jump_raw),
        one_minus_do_jump_raw: (
            leak(format!("one_minus_do_jump_raw_s{step}")),
            one_minus_do_jump_raw,
        ),
    }
}

fn apply_register_transition(
    builder: &mut PlonkBuilder,
    step: usize,
    reg_labels_old: [&'static str; REG_COUNT],
    reg_labels_new: [&'static str; REG_COUNT],
    regs_old: [Fr; REG_COUNT],
    regs_next_expected: [Fr; REG_COUNT],
    res: Bit,
    write_enable: Bit,
    dst_bits: &Bit4,
) {
    let mut regs_next_calc: [Fr; REG_COUNT] = regs_old;
    for reg in 0..REG_COUNT {
        let old_label = reg_labels_old[reg];
        let old_val = regs_old[reg];

        let neg_old = builder.mul(
            old_label,
            old_val,
            "minus_one",
            Fr::from(-1),
            leak(format!("neg_r{reg}_s{step}")),
        );
        let diff = builder.add(
            res.0,
            res.1,
            leak(format!("neg_r{reg}_s{step}")),
            neg_old,
            leak(format!("diff_r{reg}_s{step}")),
        );
        let upd_gate = builder.mul(
            write_enable.0,
            write_enable.1,
            dst_bits[reg].0,
            dst_bits[reg].1,
            leak(format!("upd_gate_r{reg}_s{step}")),
        );
        let upd = builder.mul(
            leak(format!("upd_gate_r{reg}_s{step}")),
            upd_gate,
            leak(format!("diff_r{reg}_s{step}")),
            diff,
            leak(format!("upd_r{reg}_s{step}")),
        );

        let new_label = reg_labels_new[reg];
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
        regs_next_calc, regs_next_expected,
        "register transition mismatch at step {step}"
    );
}

fn apply_memory_transition(
    builder: &mut PlonkBuilder,
    step: usize,
    mem_labels_old: [&'static str; MEM_SIZE],
    mem_labels_new: [&'static str; MEM_SIZE],
    mem_old: [Fr; MEM_SIZE],
    mem_next_expected: [Fr; MEM_SIZE],
    src1_reg_val: Bit,
    store_flag: Bit,
    addr_bits: &BitN,
) {
    let mut mem_next_calc: [Fr; MEM_SIZE] = mem_old;
    for addr in 0..MEM_SIZE {
        let old_label = mem_labels_old[addr];
        let old_val = mem_old[addr];

        let neg_old = builder.mul(
            old_label,
            old_val,
            "minus_one",
            Fr::from(-1),
            leak(format!("neg_mem{addr}_s{step}")),
        );
        let diff = builder.add(
            src1_reg_val.0,
            src1_reg_val.1,
            leak(format!("neg_mem{addr}_s{step}")),
            neg_old,
            leak(format!("mem_diff_{addr}_s{step}")),
        );
        let upd_gate = builder.mul(
            store_flag.0,
            store_flag.1,
            addr_bits[addr].0,
            addr_bits[addr].1,
            leak(format!("mem_upd_gate_{addr}_s{step}")),
        );
        let upd = builder.mul(
            leak(format!("mem_upd_gate_{addr}_s{step}")),
            upd_gate,
            leak(format!("mem_diff_{addr}_s{step}")),
            diff,
            leak(format!("mem_upd_{addr}_s{step}")),
        );
        let new_label = mem_labels_new[addr];
        let new_val = builder.add(
            old_label,
            old_val,
            leak(format!("mem_upd_{addr}_s{step}")),
            upd,
            new_label,
        );
        mem_next_calc[addr] = new_val;
    }
    assert_eq!(
        mem_next_calc, mem_next_expected,
        "memory transition mismatch at step {step}"
    );
}

fn apply_pc_transition(
    builder: &mut PlonkBuilder,
    step: usize,
    program_len: usize,
    pc_bits: &BitN,
    dst_pc_bits: &BitN,
    do_jump_raw: Bit,
    one_minus_do_jump_raw: Bit,
    active: Bit,
    halted_old: Bit,
    halt_flag: Bit,
    pc_labels_next: &[&'static str],
    pc_next_expected: usize,
) {
    let neg_halt_flag = builder.mul(
        halt_flag.0,
        halt_flag.1,
        "minus_one",
        Fr::from(-1),
        leak(format!("neg_halt_flag_s{step}")),
    );
    let one_minus_halt_flag = builder.add(
        "one",
        Fr::from(1),
        leak(format!("neg_halt_flag_s{step}")),
        neg_halt_flag,
        leak(format!("one_minus_halt_flag_s{step}")),
    );
    let active_non_halt = builder.mul(
        active.0,
        active.1,
        leak(format!("one_minus_halt_flag_s{step}")),
        one_minus_halt_flag,
        leak(format!("active_non_halt_s{step}")),
    );
    let active_halt = builder.mul(
        active.0,
        active.1,
        halt_flag.0,
        halt_flag.1,
        leak(format!("active_halt_s{step}")),
    );
    let hold_enable = builder.add(
        halted_old.0,
        halted_old.1,
        leak(format!("active_halt_s{step}")),
        active_halt,
        leak(format!("hold_enable_s{step}")),
    );
    let active_do_jump = builder.mul(
        leak(format!("active_non_halt_s{step}")),
        active_non_halt,
        do_jump_raw.0,
        do_jump_raw.1,
        leak(format!("active_do_jump_s{step}")),
    );
    let active_fallthrough = builder.mul(
        leak(format!("active_non_halt_s{step}")),
        active_non_halt,
        one_minus_do_jump_raw.0,
        one_minus_do_jump_raw.1,
        leak(format!("active_fallthrough_s{step}")),
    );

    let mut pc_next_bits: BitN = Vec::with_capacity(program_len);
    for slot in 0..program_len {
        let normal_slot = (slot + program_len - 1) % program_len;
        let normal_bit_label = pc_bits[normal_slot].0;
        let normal_bit_val = pc_bits[normal_slot].1;
        let hold_bit_label = pc_bits[slot].0;
        let hold_bit_val = pc_bits[slot].1;

        let hold_term = builder.mul(
            leak(format!("hold_enable_s{step}")),
            hold_enable,
            hold_bit_label,
            hold_bit_val,
            leak(format!("pc_hold_term_s{step}_{slot}")),
        );

        let jump_term = builder.mul(
            leak(format!("active_do_jump_s{step}")),
            active_do_jump,
            dst_pc_bits[slot].0,
            dst_pc_bits[slot].1,
            leak(format!("pc_jump_term_s{step}_{slot}")),
        );
        let fallthrough_term = builder.mul(
            leak(format!("active_fallthrough_s{step}")),
            active_fallthrough,
            normal_bit_label,
            normal_bit_val,
            leak(format!("pc_fall_term_s{step}_{slot}")),
        );
        let hold_plus_jump = builder.add(
            leak(format!("pc_hold_term_s{step}_{slot}")),
            hold_term,
            leak(format!("pc_jump_term_s{step}_{slot}")),
            jump_term,
            leak(format!("pc_hold_jump_s{step}_{slot}")),
        );
        let next_label = pc_labels_next[slot];
        let next_val = builder.add(
            leak(format!("pc_hold_jump_s{step}_{slot}")),
            hold_plus_jump,
            leak(format!("pc_fall_term_s{step}_{slot}")),
            fallthrough_term,
            next_label,
        );
        pc_next_bits.push((next_label, next_val));
        builder.boolean(next_label, next_val);
    }

    enforce_sum_one_n(
        builder,
        &pc_next_bits,
        leak(format!("pc_next_sum_s{step}")),
        leak(format!("pc_next_sum_s{step}_tmp")),
    );

    let expected_next_pc_bits = one_hot_n_with_labels(pc_labels_next, pc_next_expected);
    for slot in 0..program_len {
        assert_eq!(
            pc_next_bits[slot].1, expected_next_pc_bits[slot].1,
            "pc transition mismatch at step {step}, slot {slot}"
        );
    }
}
