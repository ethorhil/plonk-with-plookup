use crate::vm::{MEM_SIZE, REG_COUNT};

pub(crate) fn make_reg_labels(max_steps: usize) -> Vec<[&'static str; REG_COUNT]> {
    (0..=max_steps)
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

pub(crate) fn make_pc_labels(max_steps: usize, program_len: usize) -> Vec<Vec<&'static str>> {
    (0..=max_steps)
        .map(|step| {
            (0..program_len)
                .map(|slot| leak(format!("pc{slot}_s{step}")))
                .collect()
        })
        .collect()
}

pub(crate) fn make_mem_labels(max_steps: usize) -> Vec<[&'static str; MEM_SIZE]> {
    (0..=max_steps)
        .map(|step| std::array::from_fn(|addr| leak(format!("mem_{addr}_s{step}"))))
        .collect()
}

pub(crate) fn make_halt_labels(max_steps: usize) -> Vec<&'static str> {
    (0..=max_steps)
        .map(|step| leak(format!("halt_s{step}")))
        .collect()
}

pub(crate) fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}
