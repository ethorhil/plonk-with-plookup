use crate::{Instr, Op, REG_COUNT};
use std::collections::HashMap;
use std::error::Error;
use std::fmt::{Display, Formatter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DslError {
    pub line: usize,
    pub message: String,
}

impl DslError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl Display for DslError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if self.line == 0 {
            write!(f, "DSL error: {}", self.message)
        } else {
            write!(f, "DSL error on line {}: {}", self.line, self.message)
        }
    }
}

impl Error for DslError {}

#[derive(Debug, Clone)]
enum Target {
    Label(String),
    Index(usize),
}

#[derive(Debug, Clone)]
enum PendingInstr {
    Add {
        dst: usize,
        src0: usize,
        src1: usize,
    },
    Mul {
        dst: usize,
        src0: usize,
        src1: usize,
    },
    Nop,
    IsZero {
        dst: usize,
        src0: usize,
    },
    LoadImm {
        dst: usize,
        imm: i32,
    },
    AssertEq {
        src0: usize,
        src1: usize,
    },
    Mov {
        dst: usize,
        src0: usize,
    },
    LoadM {
        dst: usize,
        addr_reg: usize,
    },
    StoreM {
        addr_reg: usize,
        src_reg: usize,
    },
    Jmp {
        target: Target,
    },
    Cjmp {
        src0: usize,
        target: Target,
    },
    Halt,
}

#[derive(Debug, Clone)]
struct PendingLine {
    line: usize,
    instr: PendingInstr,
}

pub fn parse_program(src: &str) -> Result<Vec<Instr>, DslError> {
    let mut labels: HashMap<String, usize> = HashMap::new();
    let mut pending: Vec<PendingLine> = Vec::new();

    for (idx, raw_line) in src.lines().enumerate() {
        let line_no = idx + 1;
        let mut text = raw_line.split('#').next().unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }

        if let Some((label, rest)) = split_label_prefix(text) {
            if labels.insert(label.to_string(), pending.len()).is_some() {
                return Err(DslError::new(line_no, format!("duplicate label `{label}`")));
            }
            text = rest;
            if text.is_empty() {
                continue;
            }
        }

        let tokens: Vec<&str> = text.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }

        let opcode = tokens[0].to_ascii_uppercase();
        let instr = match opcode.as_str() {
            "ADD" => {
                require_arity(&tokens, 4, line_no)?;
                PendingInstr::Add {
                    dst: parse_register(tokens[1], line_no)?,
                    src0: parse_register(tokens[2], line_no)?,
                    src1: parse_register(tokens[3], line_no)?,
                }
            }
            "MUL" => {
                require_arity(&tokens, 4, line_no)?;
                PendingInstr::Mul {
                    dst: parse_register(tokens[1], line_no)?,
                    src0: parse_register(tokens[2], line_no)?,
                    src1: parse_register(tokens[3], line_no)?,
                }
            }
            "NOP" => {
                require_arity(&tokens, 1, line_no)?;
                PendingInstr::Nop
            }
            "ISZERO" => {
                require_arity(&tokens, 3, line_no)?;
                PendingInstr::IsZero {
                    dst: parse_register(tokens[1], line_no)?,
                    src0: parse_register(tokens[2], line_no)?,
                }
            }
            "LOADIMM" => {
                require_arity(&tokens, 3, line_no)?;
                PendingInstr::LoadImm {
                    dst: parse_register(tokens[1], line_no)?,
                    imm: parse_i32(tokens[2], line_no, "immediate")?,
                }
            }
            "ASSERTEQ" => {
                require_arity(&tokens, 3, line_no)?;
                PendingInstr::AssertEq {
                    src0: parse_register(tokens[1], line_no)?,
                    src1: parse_register(tokens[2], line_no)?,
                }
            }
            "MOV" => {
                require_arity(&tokens, 3, line_no)?;
                PendingInstr::Mov {
                    dst: parse_register(tokens[1], line_no)?,
                    src0: parse_register(tokens[2], line_no)?,
                }
            }
            "LOADM" => {
                require_arity(&tokens, 3, line_no)?;
                PendingInstr::LoadM {
                    dst: parse_register(tokens[1], line_no)?,
                    addr_reg: parse_register(tokens[2], line_no)?,
                }
            }
            "STOREM" => {
                require_arity(&tokens, 3, line_no)?;
                PendingInstr::StoreM {
                    addr_reg: parse_register(tokens[1], line_no)?,
                    src_reg: parse_register(tokens[2], line_no)?,
                }
            }
            "JMP" => {
                require_arity(&tokens, 2, line_no)?;
                PendingInstr::Jmp {
                    target: parse_target(tokens[1]),
                }
            }
            "CJMP" => {
                require_arity(&tokens, 3, line_no)?;
                PendingInstr::Cjmp {
                    src0: parse_register(tokens[1], line_no)?,
                    target: parse_target(tokens[2]),
                }
            }
            "HALT" => {
                require_arity(&tokens, 1, line_no)?;
                PendingInstr::Halt
            }
            _ => {
                return Err(DslError::new(
                    line_no,
                    format!("unknown opcode `{}`", tokens[0]),
                ));
            }
        };

        pending.push(PendingLine {
            line: line_no,
            instr,
        });
    }

    if pending.is_empty() {
        return Err(DslError::new(0, "empty program"));
    }

    let program_len = pending.len();
    let mut program = Vec::with_capacity(program_len);
    for entry in pending {
        let line = entry.line;
        let instr = match entry.instr {
            PendingInstr::Add { dst, src0, src1 } => Instr {
                op: Op::Add,
                dst,
                src0,
                src1: src1 as i32,
            },
            PendingInstr::Mul { dst, src0, src1 } => Instr {
                op: Op::Mul,
                dst,
                src0,
                src1: src1 as i32,
            },
            PendingInstr::Nop => Instr {
                op: Op::Nop,
                dst: 0,
                src0: 0,
                src1: 0,
            },
            PendingInstr::IsZero { dst, src0 } => Instr {
                op: Op::IsZero,
                dst,
                src0,
                src1: 0,
            },
            PendingInstr::LoadImm { dst, imm } => Instr {
                op: Op::LoadImm,
                dst,
                src0: 0,
                src1: imm,
            },
            PendingInstr::AssertEq { src0, src1 } => Instr {
                op: Op::AssertEq,
                dst: 0,
                src0,
                src1: src1 as i32,
            },
            PendingInstr::Mov { dst, src0 } => Instr {
                op: Op::Mov,
                dst,
                src0,
                src1: 0,
            },
            PendingInstr::LoadM { dst, addr_reg } => Instr {
                op: Op::LoadM,
                dst,
                src0: addr_reg,
                src1: 0,
            },
            PendingInstr::StoreM { addr_reg, src_reg } => Instr {
                op: Op::StoreM,
                dst: 0,
                src0: addr_reg,
                src1: src_reg as i32,
            },
            PendingInstr::Jmp { target } => Instr {
                op: Op::Jmp,
                dst: resolve_target(target, line, &labels, program_len)?,
                src0: 0,
                src1: 0,
            },
            PendingInstr::Cjmp { src0, target } => Instr {
                op: Op::Cjmp,
                dst: resolve_target(target, line, &labels, program_len)?,
                src0,
                src1: 0,
            },
            PendingInstr::Halt => Instr {
                op: Op::Halt,
                dst: 0,
                src0: 0,
                src1: 0,
            },
        };
        program.push(instr);
    }

    Ok(program)
}

fn split_label_prefix(input: &str) -> Option<(&str, &str)> {
    let mut chars = input.char_indices();
    while let Some((idx, ch)) = chars.next() {
        if ch == ':' {
            let label = input[..idx].trim();
            if label.is_empty() || label.chars().any(char::is_whitespace) {
                return None;
            }
            let rest = input[idx + 1..].trim();
            return Some((label, rest));
        }
        if ch.is_whitespace() {
            break;
        }
    }
    None
}

fn require_arity(tokens: &[&str], expected: usize, line: usize) -> Result<(), DslError> {
    if tokens.len() != expected {
        return Err(DslError::new(
            line,
            format!(
                "wrong operand count for `{}`: expected {}, got {}",
                tokens[0],
                expected.saturating_sub(1),
                tokens.len().saturating_sub(1)
            ),
        ));
    }
    Ok(())
}

fn parse_register(token: &str, line: usize) -> Result<usize, DslError> {
    let lowered = token.to_ascii_lowercase();
    if !lowered.starts_with('r') || lowered.len() == 1 {
        return Err(DslError::new(
            line,
            format!("invalid register `{token}` (expected r0..r3)"),
        ));
    }
    let idx: usize = lowered[1..].parse().map_err(|_| {
        DslError::new(
            line,
            format!("invalid register `{token}` (expected r0..r3)"),
        )
    })?;
    if idx >= REG_COUNT {
        return Err(DslError::new(
            line,
            format!("register out of range `{token}` (expected r0..r3)"),
        ));
    }
    Ok(idx)
}

fn parse_i32(token: &str, line: usize, what: &str) -> Result<i32, DslError> {
    token
        .parse::<i32>()
        .map_err(|_| DslError::new(line, format!("invalid {what} `{token}`")))
}

fn parse_target(token: &str) -> Target {
    if let Ok(idx) = token.parse::<usize>() {
        Target::Index(idx)
    } else {
        Target::Label(token.to_string())
    }
}

fn resolve_target(
    target: Target,
    line: usize,
    labels: &HashMap<String, usize>,
    program_len: usize,
) -> Result<usize, DslError> {
    let idx = match target {
        Target::Index(idx) => idx,
        Target::Label(name) => *labels
            .get(&name)
            .ok_or_else(|| DslError::new(line, format!("unknown label `{name}`")))?,
    };
    if idx >= program_len {
        return Err(DslError::new(
            line,
            format!("jump target {idx} out of range for program length {program_len}"),
        ));
    }
    Ok(idx)
}
