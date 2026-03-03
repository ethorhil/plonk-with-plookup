use super::labels::leak;
use super::plonk_builder::PlonkBuilder;
use crate::vm::usize_to_i32;
use ark_test_curves::bls12_381::Fr;

pub(crate) type Bit = (&'static str, Fr);
pub(crate) type Bit4 = [Bit; 4];
pub(crate) type BitN = Vec<Bit>;

pub(crate) fn one_hot4(step: usize, prefix: &str, index: usize) -> Bit4 {
    assert!(index < 4);
    let mut out: Bit4 = [("", Fr::from(0)); 4];
    for (i, item) in out.iter_mut().enumerate() {
        *item = (
            leak(format!("{prefix}_{i}_s{step}")),
            if i == index { Fr::from(1) } else { Fr::from(0) },
        );
    }
    out
}

pub(crate) fn one_hot_n(step: usize, prefix: &str, index: usize, size: usize) -> BitN {
    assert!(size > 0, "one_hot_n requires non-empty size");
    assert!(index < size);
    let mut out = Vec::with_capacity(size);
    for i in 0..size {
        out.push((
            leak(format!("{prefix}_{i}_s{step}")),
            if i == index { Fr::from(1) } else { Fr::from(0) },
        ));
    }
    out
}

pub(crate) fn one_hot_n_with_labels(labels: &[&'static str], index: usize) -> BitN {
    assert!(!labels.is_empty(), "one_hot_n_with_labels requires labels");
    assert!(index < labels.len());
    let mut out = Vec::with_capacity(labels.len());
    for (i, label) in labels.iter().copied().enumerate() {
        out.push((label, if i == index { Fr::from(1) } else { Fr::from(0) }));
    }
    out
}

pub(crate) fn enforce_sum_one_4(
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

pub(crate) fn enforce_sum_one_n(
    builder: &mut PlonkBuilder,
    bits: &BitN,
    sum_label: &'static str,
    tmp_label: &'static str,
) {
    assert!(!bits.is_empty(), "sum over empty bit vector");
    if bits.len() == 1 {
        builder.equal(bits[0].0, bits[0].1, "one", Fr::from(1));
        return;
    }

    let mut acc_label = tmp_label;
    let mut acc_val = builder.add(bits[0].0, bits[0].1, bits[1].0, bits[1].1, tmp_label);
    for idx in 2..bits.len() {
        let out_label = if idx == bits.len() - 1 {
            sum_label
        } else {
            leak(format!("{sum_label}_tmp{idx}"))
        };
        acc_val = builder.add(acc_label, acc_val, bits[idx].0, bits[idx].1, out_label);
        acc_label = out_label;
    }

    builder.const_i32_checked(sum_label, acc_val, 1);
}

pub(crate) fn enforce_index_bits(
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

pub(crate) fn enforce_index_bits_gated(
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

pub(crate) fn enforce_index_bits_n_gated(
    builder: &mut PlonkBuilder,
    step: usize,
    name: &str,
    bits: &BitN,
    index_wire: &'static str,
    index_val: Fr,
    gate_wire: &'static str,
    gate_val: Fr,
    const_labels: &[&'static str],
) {
    assert!(!bits.is_empty(), "index bits must be non-empty");
    assert!(
        bits.len() <= const_labels.len(),
        "not enough constant labels for index encoding"
    );

    for bit in bits {
        builder.boolean(bit.0, bit.1);
    }
    enforce_sum_one_n(
        builder,
        bits,
        leak(format!("{name}_sum_s{step}")),
        leak(format!("{name}_sum_s{step}_tmp")),
    );

    let (num_label, num_val) = encode_bits_n(
        builder,
        step,
        name,
        bits,
        const_labels,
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
        num_label,
        num_val,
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

pub(crate) fn encode_bits_n(
    builder: &mut PlonkBuilder,
    step: usize,
    name: &str,
    bits: &BitN,
    const_labels: &[&'static str],
    out_label: &'static str,
) -> (&'static str, Fr) {
    let mut term_labels: Vec<&'static str> = Vec::new();
    let mut term_values: Vec<Fr> = Vec::new();
    for idx in 1..bits.len() {
        let term_label = leak(format!("{name}_term{idx}_s{step}"));
        let term_value = builder.mul(
            bits[idx].0,
            bits[idx].1,
            const_labels[idx],
            Fr::from(usize_to_i32(idx, "index must fit i32")),
            term_label,
        );
        term_labels.push(term_label);
        term_values.push(term_value);
    }

    if term_values.is_empty() {
        return ("zero", Fr::from(0));
    }

    let mut acc_label = term_labels[0];
    let mut acc_val = term_values[0];
    for idx in 1..term_values.len() {
        let next_label = if idx == term_values.len() - 1 {
            out_label
        } else {
            leak(format!("{name}_num_tmp{idx}_s{step}"))
        };
        acc_val = builder.add(
            acc_label,
            acc_val,
            term_labels[idx],
            term_values[idx],
            next_label,
        );
        acc_label = next_label;
    }

    (acc_label, acc_val)
}

pub(crate) fn select_4(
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

pub(crate) fn select_n(
    builder: &mut PlonkBuilder,
    step: usize,
    name: &str,
    bits: &BitN,
    src_labels: &[&'static str],
    src_values: &[Fr],
) -> (&'static str, Fr) {
    assert_eq!(bits.len(), src_labels.len());
    assert_eq!(bits.len(), src_values.len());
    assert!(!bits.is_empty(), "select_n requires non-empty vectors");

    let mut term_labels: Vec<&'static str> = Vec::with_capacity(bits.len());
    let mut term_values: Vec<Fr> = Vec::with_capacity(bits.len());
    for idx in 0..bits.len() {
        let term_label = leak(format!("{name}_term{idx}_s{step}"));
        let term_value = builder.mul(
            bits[idx].0,
            bits[idx].1,
            src_labels[idx],
            src_values[idx],
            term_label,
        );
        term_labels.push(term_label);
        term_values.push(term_value);
    }

    if term_values.len() == 1 {
        return (term_labels[0], term_values[0]);
    }

    let mut acc_label = term_labels[0];
    let mut acc_val = term_values[0];
    for idx in 1..term_values.len() {
        let out_label = if idx == term_values.len() - 1 {
            leak(format!("{name}_sum_s{step}"))
        } else {
            leak(format!("{name}_sum_tmp{idx}_s{step}"))
        };
        acc_val = builder.add(
            acc_label,
            acc_val,
            term_labels[idx],
            term_values[idx],
            out_label,
        );
        acc_label = out_label;
    }

    (acc_label, acc_val)
}
