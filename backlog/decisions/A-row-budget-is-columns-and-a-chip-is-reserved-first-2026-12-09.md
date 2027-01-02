---
id: decision-77
title: A row budget is columns, and a chip is reserved first (2026-12-09)
date: '2027-01-02T10:55:24Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `render::stops::wrap_clamped` measures its row budget in COLUMNS, accumulated over
  grapheme clusters the way `display::truncate` already does. The `/` switcher reserves the host
  chip BEFORE truncating the identity. `report_debt_backstop` subtracts `human_held_for`, an
  in-memory credit banked when a human detaches.
- **Why (the wrap)** — every caller passes a column budget and draws the result with no wrapping of
  its own, so counting chars overflowed the row by one cell per double-width glyph and ratatui
  CLIPPED the overflow: those characters appeared on NO row at all.
- **A boundary space is a break**, which the char loop got from scanning `chars[..=width]`
  INCLUSIVELY. The first cut of the column loop broke before considering it and cost
  `"one two three"` at width 7 its `"one two"` first row — caught by the test that was already
  there, which is the argument for not rewriting a loop without one.
- **Why (the chip)** — it was reserved out of the ROOT's budget alone, so a long label and id
  saturated that budget to zero and ratatui clipped the END: the chip, which is the only field
  telling two machines' namesakes apart. `overlay_title` states the order for every other overlay.
- **A cluster wider than the WHOLE budget takes its own row and overflows.** Cutting at zero
  pushed an empty row and consumed nothing, so every remaining row was blank and that glyph — with
  everything after it — appeared on no row: the same defect at the narrow end. A review measured
  `wrap_clamped("日本語", 1, 4)` answering `["", "", "", "…"]`. Overflowing is the honest choice at
  a budget that cannot hold the glyph, because the alternative drops text and `wrap_all`'s
  scrolling callers are promised every character.
- **Evidence** — each red on revert. The wrap one fails with `row "日本" is 4 columns in a
  2-column budget`, the stall one by reproducing `["", "", "", "…"]`, and the switcher one is
  located by the label's head so that a revert fails for the right reason — it COUNTS the chip,
  as `AGENTS.md` requires of every host-chip site.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

