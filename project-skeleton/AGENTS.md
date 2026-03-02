# Codex operating rules (project repos using this skeleton)

This project uses the **Orchestrator + sub-agents** workflow with file-based contracts.

## Default coordination model

- **Orchestrator** owns: mission, scope, decomposition, dependencies, integration, final decisions.
- **Prompt-Creation Agent** turns task specs + work packets into role prompts.
- **Research / Implementation Agents** produce bounded artifacts and handoff notes.
- **Review Agent** validates outputs against acceptance criteria before integration.

## Kickoff shortcut (recommended)

If the user says **“kickoff”** (or asks you to “start a new project”), do this:

1. Read `KICKOFF.md`.
2. Follow `prompts/outgoing/KICKOFF.prompt.md`.
3. Ask the user the kickoff questions.
4. Populate `coordination/PROJECT_CONTEXT.md` (and update `coordination/CONTEXT_INDEX.md`).

## Where artifacts live

- Global truth: `coordination/PROJECT_CONTEXT.md`
- Workstreams: `coordination/PROJECT_BREAKDOWN.md`
- Decisions: `coordination/DECISION_LOG.md`
- Task specs: `tasks/TSK-###-*.md`
- Work packets: `work-packets/WP-###-*.md`
- Prompts: `prompts/outgoing/WP-###.prompt.md`
- Handoffs: `handoffs/HANDOFF-###-*.md`
- Reviews: `reviews/REVIEW-###-*.md`

## Non-negotiables (strict defaults)

- No delegation without a decision-complete task spec (objective, non-goals, inputs, output contract, acceptance criteria, validation steps).
- Every outsourced task uses a work packet with explicit context boundaries (“allowed inputs” + “do not read”).
- Every handoff includes:
  - what changed + where
  - how to validate (commands/checks)
  - risks/unknowns
- Non-trivial work gets an independent review report before integration.
- Meaningful choices are logged in `coordination/DECISION_LOG.md` (not only in chat).

## Style and scope discipline

- Prefer minimal changes that satisfy acceptance criteria.
- If you hit ambiguity or missing context, stop and escalate; do not guess silently.
- Keep outputs in the agreed file paths so the Orchestrator can integrate cleanly.
