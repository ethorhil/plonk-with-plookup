# Work Packet — WP-<###> <SHORT SLUG>

> Orchestrator → Sub-Agent. This file bounds context and defines deliverables. Do not delete headings.

## Role (required)

`<Researcher | Implementer | Reviewer>`

## Single-sentence goal (required)

<One sentence that defines success.>

## Linked task spec (required)

- Task spec: `tasks/TSK-###-*.md`

## Timebox (required)

- Budget: `<e.g., 60–120 minutes>` (or `<N>` focused passes)

## Deliverables (required)

Exact artifacts to produce:

- `<path>` — <what to write here>
- `handoffs/HANDOFF-###-*.md` — handoff notes (required)

## Context pack (required)

### Allowed inputs (required)

The sub-agent is allowed to read/use only:

- `<path>`
- `<path>`

### Key excerpts (optional but recommended)

Include only load-bearing excerpts with file/section labels:

```text
<file: path/to/file>
<excerpt>
```

### Context summary (required)

<Short summary of current state and constraints.>

### Do not read (required)

Explicit boundaries (unless escalated to the Orchestrator):

- `<path or directory>`

## Questions to answer (required)

Bounded questions the agent must answer (or “N/A” for pure implementation):

1. <question 1>
2. <question 2>

## Output format (required)

The agent’s response must include:

1) A brief summary (bullets)
2) Links/paths to produced artifacts
3) Validation notes (what was run/checked, what wasn’t)
4) Open questions / stop conditions hit (if any)

## Stop conditions (required)

If any of these occur, stop and escalate to the Orchestrator:

- Missing/contradictory requirements in the task spec
- Required inputs are not available within “allowed inputs”
- The work expands beyond the timebox or boundaries
- A decision is required that is not logged

