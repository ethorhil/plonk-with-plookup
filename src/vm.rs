use ark_test_curves::bls12_381::Fr;

pub const STEPS: usize = 4;
pub const REG_COUNT: usize = 4;
pub const PROG_LEN: usize = 4;
pub const MEM_SIZE: usize = 16;

pub(crate) const OP_COUNT: usize = 12;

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
    LoadM = 9,
    StoreM = 10,
    Halt = 11,
}

impl Op {
    pub(crate) fn code(self) -> i32 {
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

pub type Program = Vec<Instr>;

pub fn demo_program() -> Program {
    vec![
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
    vec![
        Instr {
            op: Op::Add,
            dst: 2,
            src0: 0,
            src1: 1,
        },
        Instr {
            op: Op::Add,
            dst: 3,
            src0: 2,
            src1: 1,
        },
        Instr {
            op: Op::Mul,
            dst: 2,
            src0: 2,
            src1: 3,
        },
        Instr {
            op: Op::Nop,
            dst: 0,
            src0: 0,
            src1: 0,
        },
    ]
}

pub fn branching_program() -> Program {
    vec![
        Instr {
            op: Op::IsZero,
            dst: 3,
            src0: 0,
            src1: 0,
        },
        Instr {
            op: Op::Cjmp,
            dst: 3,
            src0: 3,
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
    ]
}

pub(crate) struct ExecutionTrace {
    pub(crate) regs: Vec<[Fr; REG_COUNT]>,
    pub(crate) pcs: Vec<usize>,
    pub(crate) mems: Vec<[Fr; MEM_SIZE]>,
    pub(crate) halted: Vec<Fr>,
}

pub(crate) fn validate_program(program: &[Instr]) {
    assert!(!program.is_empty(), "program must not be empty");
    let program_len = program.len();
    for instr in program {
        validate_instruction(instr, program_len);
    }
}

pub(crate) fn validate_instruction(instr: &Instr, program_len: usize) {
    assert!(instr.src0 < REG_COUNT, "src0 register index out of range");
    if op_uses_src1_register(instr.op) {
        let _ = src1_register_index(instr.src1);
    }

    match instr.op {
        Op::Add | Op::Mul | Op::IsZero | Op::LoadImm | Op::Mov | Op::LoadM => {
            assert!(instr.dst < REG_COUNT, "dst register index out of range");
        }
        Op::StoreM | Op::AssertEq | Op::Nop | Op::Halt => {}
        Op::Cjmp | Op::Jmp => {
            assert!(instr.dst < program_len, "jump target out of program range");
        }
    }
}

pub(crate) fn usize_to_i32(value: usize, err: &str) -> i32 {
    value.try_into().expect(err)
}

pub(crate) fn op_writes_register(op: Op) -> bool {
    matches!(
        op,
        Op::Add | Op::Mul | Op::IsZero | Op::LoadImm | Op::Mov | Op::LoadM
    )
}

pub(crate) fn op_uses_src1_register(op: Op) -> bool {
    matches!(op, Op::Add | Op::Mul | Op::AssertEq | Op::StoreM)
}

pub(crate) fn op_is_jump(op: Op) -> bool {
    matches!(op, Op::Cjmp | Op::Jmp)
}

pub(crate) fn op_is_memory(op: Op) -> bool {
    matches!(op, Op::LoadM | Op::StoreM)
}

pub(crate) fn src1_register_index(src1: i32) -> usize {
    let idx: usize = src1
        .try_into()
        .expect("src1 must be non-negative when used as register index");
    assert!(idx < REG_COUNT, "src1 register index out of range");
    idx
}

pub(crate) fn mem_address_index(value: Fr) -> usize {
    for idx in 0..MEM_SIZE {
        if value == Fr::from(usize_to_i32(idx, "memory index must fit i32")) {
            return idx;
        }
    }
    panic!("memory address out of range: expected 0..{}", MEM_SIZE - 1);
}

pub(crate) fn execute(program: &[Instr], x: Fr, max_steps: usize) -> ExecutionTrace {
    let program_len = program.len();
    let mut regs = [x, Fr::from(1), Fr::from(0), Fr::from(0)];
    let mut mem = [Fr::from(0); MEM_SIZE];
    let mut pc = 0usize;
    let mut halted = Fr::from(0);

    let mut regs_trace = Vec::with_capacity(max_steps + 1);
    let mut pc_trace = Vec::with_capacity(max_steps + 1);
    let mut mem_trace = Vec::with_capacity(max_steps + 1);
    let mut halted_trace = Vec::with_capacity(max_steps + 1);
    regs_trace.push(regs);
    pc_trace.push(pc);
    mem_trace.push(mem);
    halted_trace.push(halted);

    for _ in 0..max_steps {
        if halted == Fr::from(0) {
            let instr = program[pc];
            let fallthrough_pc = (pc + 1) % program_len;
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
                Op::LoadM => {
                    let addr = mem_address_index(regs[instr.src0]);
                    regs[instr.dst] = mem[addr];
                    pc = fallthrough_pc;
                }
                Op::StoreM => {
                    let src1 = src1_register_index(instr.src1);
                    let addr = mem_address_index(regs[instr.src0]);
                    mem[addr] = regs[src1];
                    pc = fallthrough_pc;
                }
                Op::Halt => {
                    halted = Fr::from(1);
                }
            }
        }

        regs_trace.push(regs);
        pc_trace.push(pc);
        mem_trace.push(mem);
        halted_trace.push(halted);
    }

    ExecutionTrace {
        regs: regs_trace,
        pcs: pc_trace,
        mems: mem_trace,
        halted: halted_trace,
    }
}
