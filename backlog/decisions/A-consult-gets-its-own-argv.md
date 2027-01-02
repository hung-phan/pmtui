---
id: decision-39
title: A consult gets its own argv
date: '2027-01-02T10:54:44Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Worker launch and the codex identity" group in `docs/decisions.md`.

- **Decision** — `src/worker/supervisor.rs:65`: a fully qualified model id, `--bare`, and a
  shell `timeout`, rather than reusing the stream-json worker builder.
- **Evidence** — `--model` must be a FULLY QUALIFIED id: a short or wrong one is ignored
  SILENTLY and bills at the ambient model. There is no `--max-turns` on this CLI, so the clock
  is the only always-applying bound. argv[0] is `env`, so a missing `claude` is exit 127, not a
  spawn error.
- **Rejected** — reusing the worker builder, and dismissing an exit 127 as "the spawn would have
  failed" — that hides a real bug.
- **Consequence** — the timeout is the bound; keep the model id qualified.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

