---
id: decision-54
title: A paused row gets its own shape, because its bucket cannot give it one
date: '2027-01-02T10:54:59Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `status_glyph` draws `PAUSED_GLYPH` (`⊘`) for a row with `enabled == false`, while
  `status_category` still buckets it as idle. The header tallies call `category_glyph` with a
  bucket directly, so `○ N idle` and its count do not move and a paused row still adds to no call
  to action.
- **Evidence** — paused buckets as idle ON PURPOSE, so it drew the idle `○` in the idle hue, and
  the only things separating "switched off" from "quiet but alive" were the row's dim and the word
  `paused` on its SECOND line. User, scanning the list: *"the color is not that good to know
  whether it is active or pause when you look fast"*. A fast look is line ONE — the glyph and the
  name — and line one said the same thing for both. This is the same rule the stuck bucket already
  has its own entry for: hue alone is no distinction for a colour-blind reader or a theme that
  flattens colours, so the SHAPE has to differ.
- **Rejected** — a new BUCKET for paused, which would move the header counts and make a paused row
  stop being counted as idle; the seam is the row's glyph, not the tally's. `◌` (dotted circle),
  which is one more subtle shape when subtlety is the complaint. And recolouring alone, for the
  reason above.
- **Consequence** — `⊘` stays inside the `●`/`○`/`◐` circle family, so a row still reads as one
  system, and it is one column, the same width class as those three, so no row's width arithmetic
  moves. It reaches the SESSIONS list, the Task board's cards and the preview head together,
  because all three read `status_glyph`. A row whose terminal is gone but which the supervisor
  would still resume keeps `○`: it is quiet, not switched off.
- **Already true, and worth not re-doing** — `row_order` sinks paused rows below live ones already
  ("asked and answered by the human"), so the live set is contiguous. The one residue its comment
  admits is that a live child of a paused parent is drawn last, because the sort places roots and
  the subtree follows.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

