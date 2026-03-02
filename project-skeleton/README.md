# Project Skeleton (copy into a new repo)

This folder is meant to be copied into the **root of a new project repository**.

## Recommended flow

### Option A — Let Codex write the context files (recommended)

1. Open the project repo in Codex.
2. Say **“kickoff”** (or open `KICKOFF.md` and follow the instructions).
3. Answer the kickoff questions; Codex will populate `coordination/PROJECT_CONTEXT.md`.

### Option B — Fill the files yourself

1. Fill `coordination/PROJECT_CONTEXT.md`
2. Fill `coordination/PROJECT_BREAKDOWN.md`
3. Write 1–3 task specs in `tasks/`
4. Create work packets in `work-packets/`
5. Generate prompts in `prompts/outgoing/`
6. Collect outputs in `handoffs/` and reviews in `reviews/`

## What’s inside

- `coordination/` — global context, breakdown, decision log, context index
- `tasks/` — task specs (unit of execution/delegation)
- `work-packets/` — bounded assignments to sub-agents
- `prompts/` — prompts you send/receive
- `handoffs/` — what sub-agents return
- `reviews/` — independent reviews against acceptance criteria
- `research/` — research artifacts
- `sprints/` — sprint plans and snapshots
- `templates/` — the contracts (copied templates; keep them in sync as desired)
