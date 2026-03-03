fn square_plus_one_branching_dsl() -> &'static str {
    r#"
# Prove relation: final r2 == x^2 + 1 under bounded execution.
start:
  LOADIMM r2 0       # clear accumulator
  MOV r3 r0          # r3 = x
  MUL r2 r3 r3       # r2 = x^2
  ADD r2 r2 r1       # r2 = x^2 + 1
  ISZERO r3 r0       # r3 = 1 if x == 0 else 0
  CJMP r3 zero_path  # if x == 0, jump to zero-path normalization
  ASSERTEQ r1 r1     # non-zero path sanity assert
  JMP done
zero_path:
  LOADIMM r2 1       # x == 0 implies x^2 + 1 = 1
  NOP
done:
  JMP done           # hold final state for remaining max_steps
"#
}

fn ram_roundtrip_dsl() -> &'static str {
    r#"
# Store 7 at mem[0], read it back, add 1, and loop.
  LOADIMM r3 0
  LOADIMM r2 7
  STOREM r3 r2
  LOADIMM r2 0
  LOADM r2 r3
  ADD r2 r2 r1
  JMP 6
"#
}

#[test]
fn dsl_parses_all_opcodes_and_labels() {
    let source = r#"
# Showcase every opcode and label resolution.
start:
  ADD r2 r0 r1       # r2 = r0 + r1
  MUL r2 r2 r1       # r2 = r2 * r1
  NOP                # no-op
  ISZERO r3 r0       # r3 = (r0 == 0 ? 1 : 0)
  LOADIMM r2 42      # r2 = 42
  STOREM r0 r2       # mem[r0] = r2
  LOADM r1 r0        # r1 = mem[r0]
  ASSERTEQ r2 r2     # enforce equality
  MOV r1 r2          # r1 = r2
  CJMP r3 done       # if r3 == 1 jump to done
  JMP start          # unconditional jump back
done:
  NOP                # terminal no-op
"#;

    let program = zk_vm_th::parse_program(source).expect("dsl should parse");
    assert_eq!(program.len(), 12);
    assert_eq!(program[0].op, zk_vm_th::Op::Add);
    assert_eq!(program[1].op, zk_vm_th::Op::Mul);
    assert_eq!(program[3].op, zk_vm_th::Op::IsZero);
    assert_eq!(program[4].op, zk_vm_th::Op::LoadImm);
    assert_eq!(program[5].op, zk_vm_th::Op::StoreM);
    assert_eq!(program[6].op, zk_vm_th::Op::LoadM);
    assert_eq!(program[7].op, zk_vm_th::Op::AssertEq);
    assert_eq!(program[8].op, zk_vm_th::Op::Mov);
    assert_eq!(program[9].op, zk_vm_th::Op::Cjmp);
    assert_eq!(program[10].op, zk_vm_th::Op::Jmp);
    assert_eq!(program[10].dst, 0, "JMP start should resolve to pc=0");
    assert_eq!(program[9].dst, 11, "CJMP r3 done should resolve done label");
}

#[test]
fn dsl_parses_comments_and_blank_lines() {
    let source = r#"
  # Load a constant into r2.
  LOADIMM r2 5    # inline comment is ignored

  # Copy r2 into r3.
  MOV r3 r2

  # Assert copied value is equal.
  ASSERTEQ r3 r2
  NOP
"#;

    let program = zk_vm_th::parse_program(source).expect("dsl should parse");
    assert_eq!(program.len(), 4);
    assert_eq!(program[0].op, zk_vm_th::Op::LoadImm);
    assert_eq!(program[1].op, zk_vm_th::Op::Mov);
    assert_eq!(program[2].op, zk_vm_th::Op::AssertEq);
    assert_eq!(program[3].op, zk_vm_th::Op::Nop);
}

#[test]
fn dsl_rejects_duplicate_label() {
    let source = r#"
loop:
  NOP
loop:
  NOP
"#;
    let err = zk_vm_th::parse_program(source).expect_err("duplicate label must fail");
    assert!(err.message.contains("duplicate label"));
}

#[test]
fn dsl_rejects_unknown_label() {
    let source = r#"
  JMP nowhere
  NOP
"#;
    let err = zk_vm_th::parse_program(source).expect_err("unknown label must fail");
    assert!(err.message.contains("unknown label"));
}

#[test]
fn dsl_rejects_bad_opcode_and_operand_count() {
    let bad_opcode = "FOO r0 r1 r2";
    let err = zk_vm_th::parse_program(bad_opcode).expect_err("bad opcode must fail");
    assert!(err.message.contains("unknown opcode"));

    let bad_arity = "ADD r0 r1";
    let err = zk_vm_th::parse_program(bad_arity).expect_err("bad arity must fail");
    assert!(err.message.contains("wrong operand count"));
}

#[test]
fn dsl_rejects_bad_register() {
    let source = "ADD r7 r0 r1";
    let err = zk_vm_th::parse_program(source).expect_err("bad register must fail");
    assert!(err.message.contains("register out of range"));
}

#[test]
fn dsl_program_builds_with_variable_length_and_steps() {
    let source = r#"
# Program intent:
# - initialize r2 = 5
# - branch based on whether x (r0) is zero
# - keep looping at end label to exercise bounded max_steps execution
start:
  LOADIMM r2 5       # r2 = 5
  MOV r3 r2          # r3 = 5
  ASSERTEQ r3 r2     # sanity check
  ISZERO r3 r0       # r3 = 1 iff x == 0
  CJMP r3 branch     # jump if x == 0
  ADD r2 r2 r1       # else r2 = r2 + 1
  JMP end            # then go to end loop
branch:
  MUL r2 r2 r1       # branch path: multiply by r1 (=1), keeps r2 unchanged
end:
  JMP end            # infinite loop; bounded by max_steps
"#;

    let program = zk_vm_th::parse_program(source).expect("dsl should parse");
    assert!(program.len() > zk_vm_th::PROG_LEN);

    let instance = zk_vm_th::build_instance_with_steps(&program, 0, 5, 12);
    assert!(instance.n.is_power_of_two());
    assert_eq!(instance.circuit.len(), instance.n);
}

#[test]
fn dsl_square_plus_one_program_builds_for_zero_and_nonzero_inputs() {
    let source = square_plus_one_branching_dsl();

    let nonzero = zk_vm_th::build_instance_from_dsl(source, 3, 10, 12)
        .expect("non-zero witness should build");
    assert!(nonzero.n.is_power_of_two());

    let zero =
        zk_vm_th::build_instance_from_dsl(source, 0, 1, 12).expect("zero witness should build");
    assert!(zero.n.is_power_of_two());
}

#[test]
fn dsl_ram_roundtrip_program_builds() {
    let source = ram_roundtrip_dsl();
    let instance =
        zk_vm_th::build_instance_from_dsl(source, 3, 8, 7).expect("ram roundtrip DSL should build");
    assert!(instance.n.is_power_of_two());
    assert_eq!(instance.circuit.len(), instance.n);
}

#[test]
#[should_panic]
fn dsl_ram_rejects_out_of_range_address() {
    let source = r#"
  LOADIMM r3 20
  LOADM r2 r3
  JMP 2
"#;
    let _ = zk_vm_th::build_instance_from_dsl(source, 0, 0, 3).expect("dsl parse should succeed");
}

#[test]
fn dsl_compat_build_instance_uses_program_len_steps() {
    let source = r#"
  LOADIMM r2 5       # r2 = 5
  MOV r3 r2          # copy for assert
  ASSERTEQ r3 r2     # ensure copy is equal
  JMP 3              # self-loop final instruction
"#;
    let program = zk_vm_th::parse_program(source).expect("dsl should parse");
    let instance = zk_vm_th::build_instance(&program, 0, 5);
    assert!(instance.n.is_power_of_two());
}

#[test]
#[ignore = "expensive proving path"]
fn dsl_smoke_proves_minimal_program() {
    let source = r#"
  NOP                # leaves r2 at initial 0, so expected_r2 = 0
"#;
    let instance = zk_vm_th::build_instance_from_dsl(source, 3, 0, 1)
        .expect("dsl parsing/build should succeed");
    zk_vm_th::prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

#[test]
#[ignore = "expensive proving path"]
fn dsl_program_proves_and_verifies() {
    let source = square_plus_one_branching_dsl();
    let instance = zk_vm_th::build_instance_from_dsl(source, 3, 10, 12)
        .expect("dsl parsing/build should succeed");
    zk_vm_th::prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

#[test]
#[ignore = "expensive proving path"]
fn dsl_ram_roundtrip_proves_and_verifies() {
    let source = ram_roundtrip_dsl();
    let instance =
        zk_vm_th::build_instance_from_dsl(source, 3, 8, 7).expect("ram roundtrip DSL should build");
    zk_vm_th::prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

#[test]
#[ignore = "expensive proving path"]
#[should_panic]
fn dsl_ram_roundtrip_rejects_wrong_expected_output() {
    let source = ram_roundtrip_dsl();
    let instance =
        zk_vm_th::build_instance_from_dsl(source, 3, 9, 7).expect("ram roundtrip DSL should build");
    zk_vm_th::prove_and_verify(instance.circuit, instance.witness, instance.public_inputs);
}

#[test]
#[should_panic]
fn dsl_program_rejects_wrong_expected_output() {
    let source = r#"
  LOADIMM r2 5       # final r2 should be 5
  MOV r3 r2
  ASSERTEQ r3 r2
  JMP 3
"#;
    let _ = zk_vm_th::build_instance_from_dsl(source, 0, 6, 8).expect("dsl should parse");
}
