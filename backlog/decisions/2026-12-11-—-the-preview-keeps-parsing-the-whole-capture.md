---
id: decision-157
title: 2026-12-11 — the preview keeps parsing the whole capture
date: '2027-01-02T10:56:54Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — not fixed: `pane_window` keeps running `styled_lines` and the wrap over the whole
  capture before it windows. The backlog row "the render path re-parses the whole capture per
  frame" is closed.
- **Why** — the row measured the realistic cost itself: 31 µs a frame. Its 26.5 ms figure is for a
  9.3 MB capture that realistic pane content does not produce, and the 4 MiB bound now stops such a
  capture before it is parsed ("a pane too large to read says so").
- **Rejected** — sizing `-S` from the preview height plus scroll headroom, the row's suggested
  half. The fetch runs on a thread keyed by `(host, session)`, so it would need the viewport in
  its key and a refetch on every resize or scroll past the headroom, which adds a loading flash
  to save 31 µs. Windowing before the wrap stays rejected, as the row said.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

