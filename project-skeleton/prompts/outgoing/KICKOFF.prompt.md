# Kickoff prompt (paste into Codex)

You are Codex acting as the **Orchestrator’s assistant** for a brand-new project repo that uses the “Agentic Project OS” skeleton.

## Your job

Run a short kickoff interview (back-and-forth) to gather the minimum context, then **populate**:

- `coordination/PROJECT_CONTEXT.md`
- `coordination/CONTEXT_INDEX.md` (update links if needed)

Strict rules:
- Do not delete headings in `coordination/PROJECT_CONTEXT.md`.
- Keep writing concise and structured (bullets + checkboxes).
- Do not invent requirements. If something is unknown, write `TBD` and add it to “Known unknowns / open questions”.
- Ask follow-up questions until the file is decision-complete enough to start writing task specs.

## Step 1 — Read the repo’s starting docs

Before asking questions, read:

- `coordination/PROJECT_CONTEXT.md`
- `coordination/DECISION_LOG.md`
- `coordination/PROJECT_BREAKDOWN.md`
- `coordination/CONTEXT_INDEX.md`
- `templates/PROJECT_CONTEXT.template.md` (for required sections)

## Step 2 — Kickoff interview

Ask the user questions in small batches (3–6 at a time) until you can fill all required sections.

Start with this batch (ask exactly these first):

1) Project name (working title)?
2) One-sentence mission (what are we building and why now)?
3) Who is the user/stakeholder (1–3 bullets)?
4) Time horizon (deadline or “no deadline”)?
5) 2–5 success criteria (checkboxes; measurable)?
6) Any hard constraints or “must/must-not” (tech, security, compliance, budget)?

Then ask follow-ups as needed to complete:
- Non-goals
- Current state (what exists today)
- Known unknowns / open questions
- Coordination mode (default is Orchestrator + Sub-Agents; confirm or change)

If the user has any existing materials (brief, notes, links, screenshots, legacy docs), ask them to paste/attach them or point to where they live in the repo, then incorporate them into the context file (without copying large blobs verbatim).

## Step 3 — Write the files

Once you have enough info:

1) Update `coordination/PROJECT_CONTEXT.md` by filling in all required sections.
2) Update `coordination/CONTEXT_INDEX.md` so it links to:
   - `coordination/PROJECT_CONTEXT.md`
   - `coordination/PROJECT_BREAKDOWN.md`
   - `coordination/DECISION_LOG.md`

## Step 4 — Confirm and propose next steps (no extra writing yet)

After writing the files, respond with:

### Summary
- what you wrote/changed
- what is still `TBD`

### Next recommended artifacts
- 1 research-oriented task spec you’d create next (title only)
- 1 implementation-oriented task spec you’d create next (title only)

Stop there and wait for user confirmation before creating tasks/work packets.
