use super::labels::leak;
use ark_test_curves::bls12_381::Fr;
use plonk_with_plookup::circuit::{Circuit, Operation};
use std::collections::HashMap;

pub(crate) struct PlonkBuilder {
    pub(crate) circuit: Circuit<'static>,
    pub(crate) witness_a: Vec<Fr>,
    pub(crate) witness_b: Vec<Fr>,
    pub(crate) witness_c: Vec<Fr>,
    pub(crate) public_inputs: Vec<Fr>,
    wire_values: HashMap<&'static str, Fr>,
    unique: u64,
}

impl PlonkBuilder {
    pub(crate) fn new() -> Self {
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

    pub(crate) fn record_wire(&mut self, label: &'static str, value: Fr) {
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

    pub(crate) fn public_input(&mut self, wire: &'static str, value: Fr) {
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

    pub(crate) fn const_i32(&mut self, wire: &'static str, value: i32) {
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

    pub(crate) fn const_i32_checked(&mut self, wire: &'static str, wire_value: Fr, expected: i32) {
        assert_eq!(
            wire_value,
            Fr::from(expected),
            "expected {wire} == {expected}"
        );
        self.const_i32(wire, expected);
    }

    pub(crate) fn empty(&mut self) {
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

    pub(crate) fn lookup_empty(
        &mut self,
        a_label: &'static str,
        a_val: Fr,
        b_label: &'static str,
        b_val: Fr,
        c_label: &'static str,
        c_val: Fr,
    ) {
        self.circuit
            .add_constraint_with_lookup(a_label, Operation::Empty, b_label, c_label);
        self.witness_a.push(a_val);
        self.witness_b.push(b_val);
        self.witness_c.push(c_val);
        self.record_wire(a_label, a_val);
        self.record_wire(b_label, b_val);
        self.record_wire(c_label, c_val);
    }

    pub(crate) fn boolean(&mut self, bit: &'static str, bit_value: Fr) {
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

    pub(crate) fn add(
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

    pub(crate) fn mul(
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

    pub(crate) fn equal(
        &mut self,
        lhs_label: &'static str,
        lhs_val: Fr,
        rhs_label: &'static str,
        rhs_val: Fr,
    ) {
        self.add(lhs_label, lhs_val, "zero", Fr::from(0), rhs_label);
        assert_eq!(lhs_val, rhs_val, "equality witness mismatch");
    }

    pub(crate) fn assert_zero(&mut self, wire_label: &'static str, wire_val: Fr) {
        self.equal(wire_label, wire_val, "zero", Fr::from(0));
    }
}
