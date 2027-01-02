---
id: decision-79
title: >-
  A wheel tick's "did the selection change?" answer is keyed on `(host, id)`
  (2026-12-09)
date: '2027-01-02T10:55:26Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `board_wheel_column` compares `(view.host, view.id)`, like `open_board_session`
  two functions above it.
- **Evidence** — the id alone is unique within ONE registry, so a tick between two same-id rows in
  one board lane answered `false` while `binding_applies` — which reads `v.host` — had in fact
  changed the card's chips; `event_dispatch` turns that `false` into "keep coalescing", so a queued
  click could land on stale chips. Third shipped instance of the `RowKey` rule.
- **Consequence** — the backlog row named three sites and two were already gone:
  `render/decisions.rs` and `render/turns.rs` both read `render::AuditSource`, which resolves
  `(host, id)`. A row's own claim can go stale between filing and fixing.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

