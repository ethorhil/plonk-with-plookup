# Project Context — zk_vm_th

> Keep this file short and stable. Do not delete headings. Tip: if you want Codex to write this for you, run `KICKOFF.md`.

## Coordination mode (required)

- Mode: `Orchestrator + Sub-Agents`
- Orchestrator: `ethorhil`

## Mission (required)

Build a toy zkVM circuit (straight-line register VM) powered by my PLONK(+lookup) implementation, to validate end-to-end feasibility (prove + verify a tiny program).

## Success criteria (required)

- [ ] End-to-end: generate a proof and verify it for a tiny “program executed in a VM” statement (`x^2 + 1 = 10` with witness `x = 3`).
- [ ] Negative test: corrupt the witness and verification fails (no stubs).
- [ ] Demo binary runs locally and prints “verified”.

## Constraints (required)

- Time: no deadline
- Quality/safety: toy project; correctness > performance; bugs ok; no stubs
- Technical: Rust; proving backend pinned to `ethorhil/plonk-with-plookup`
- Operational: none

## Stakeholders (required)

- Primary: `ethorhil`
- Reviewers/approvers: `ethorhil`
- Users: `ethorhil`

## Non-goals (required)

- Performance / proving speed
- Production-grade security or audits
- A general-purpose zkVM (beyond the toy MVP)

## Current state (required)

- This repo currently contains only the project skeleton files.
- PLONK implementations live elsewhere:
  - `ethorhil/plonk-with-plookup` (primary backend for this project)
  - `ethorhil/plonk-rs` (older/simpler PLONK)

## Known unknowns / open questions (required)

- Whether `plonk-with-plookup`’s current “public input” handling is sufficient for a reusable “program as public input” zkVM circuit (likely not; acceptable for MVP).
- Whether we want to extend v1 with lookups, branching, or memory after MVP.

## Decision log (required)

- Decision log: `coordination/DECISION_LOG.md`

## Terminology (optional)

- <term>: <definition>
