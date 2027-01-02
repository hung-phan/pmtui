---
id: decision-12
title: A task card does not repeat its own name
date: '2027-01-02T10:54:16Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — the card's summary row draws `work_summary` or nothing, and the row takes ZERO
  height when there is none.
- **Evidence** — the summary used to fall back to the row's LABEL, which the card's own title bar
  already carries, so every session without a task title printed its name twice. Seen on a real
  fleet where no session had one — which is the common case, since a title comes from `--title` or
  the create form. Reserving the two rows regardless was the first fix and only traded the
  duplication for two blank rows, so the constraint collapses instead.
- **Consequence** — NOT a shorter card. `CARD_ROWS` is still 9 and the last constraint is
  `Min(0)`, so the two rows move to the bottom of the card and the lane still fits the same number.
  Review caught this entry claiming otherwise, and the code comment claiming the blank rows were
  gone: they are drawn, just relocated. What is fixed is the duplication, which was the defect.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

