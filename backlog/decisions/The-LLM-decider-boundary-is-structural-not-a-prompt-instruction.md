---
id: decision-33
title: The LLM decider boundary is structural, not a prompt instruction
date: '2027-01-02T10:54:37Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "The decider boundary" group in `docs/decisions.md`.

- **Decision** — `src/advise/`: pure functions enforce the boundary. The verdict is an INDEX
  into the harness's own options.
- **Evidence** — an index makes hallucinated option text unrepresentable. Supervisor-authored
  text is REJECTED on any control byte, while harness-quoted worker text is sanitized.
- **Rejected** — a retry or a canned fallback: every failure returns `Err(Refusal)` and
  escalates.
- **Consequence** — `decide_kind` stays byte-pure (`Tier`, `StopKind`, `RiskClass` only), and
  the worker nudge is derived only from agent-authored inputs and fixed protocol structure.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

