---
id: decision-97
title: A pane this dashboard cannot resize is wrapped (2026-12-05)
date: '2027-01-02T10:55:46Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `reflow_line_cols` wraps a remote pane's rows to `preview_text_cols` instead of
  truncating them, chosen by `v.host.is_some()`. Wrapping happens inside `pane_window`, BEFORE the
  tail/scroll window.
- **Evidence** — the far session's window was **184 columns** (that dashboard fits it to its own
  preview) against a 95-column preview here, so `clamp_line_cols` cut every row and took Claude's
  box-drawing with it — reported as "weird character". A local pane does not have this problem
  because `fit_agent_pane` resizes it to the budget first.
- **Rejected** — resizing the far window: it belongs to that machine's dashboard, which re-fits it
  on every frame its own preview draws that row, so the two would flap. Also rejected: truncating
  on grapheme boundaries only — it stops the halved characters but still loses the right-hand side
  of every row, which is most of a 184-column transcript.
- **Consequence** — a remote transcript costs more vertical room (a 184-column rule becomes two
  rows). `want` counts SCREEN rows, so wrapping must precede the window or the tail overflows its
  region.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

