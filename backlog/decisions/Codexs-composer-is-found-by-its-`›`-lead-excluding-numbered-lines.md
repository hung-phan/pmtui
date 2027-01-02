---
id: decision-130
title: Codex's composer is found by its `›` lead, excluding numbered lines
date: '2027-01-02T10:56:22Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — `src/tmux/activity.rs:408`. Presence is the signal, never a count.
- **Evidence** — codex ALWAYS carries a rotating placeholder, so no bare-prompt test can ever
  fire on it. Codex also echoes submitted user turns with `›`, so counting occurrences means
  nothing.
- **Rejected** — admitting numbered lines. Codex marks a selected dialog choice with the same
  `›`; without the exclusion, free text would be typed at a pane awaiting a digit.
- **Consequence** — the predicate is only meaningful on a codex pane (see the gate above).
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

