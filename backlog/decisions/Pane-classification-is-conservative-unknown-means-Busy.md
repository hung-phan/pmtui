---
id: decision-128
title: 'Pane classification is conservative: unknown means Busy'
date: '2027-01-02T10:56:20Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — `src/tmux/activity.rs:28`. Busy detection takes precedence; Idle fires only at
  a confidently empty prompt and is position-independent.
- **Evidence** — the real UI draws a multi-line statusline below the prompt, so the prompt is
  never the last line, and the same bare `❯` is drawn while generating.
- **Rejected** — treating an ambiguous capture as Idle.
- **Consequence** — a nudge is never typed mid-response, at the cost of a slower wake.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

