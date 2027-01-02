---
id: decision-65
title: A session is three lines
date: '2027-01-02T10:55:11Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — identity line (glyph + name only, never shortened), state line, blank. The
  state line is indented `ROW_DETAIL_INDENT = 4` (`src/bin/pmtui/render/rows.rs:45`) and carries
  the state word, the `[A]`/`[S]` tag, the cadence, the engine, the `user` chip and the age
  flush RIGHT.
- **Evidence** — it used to be one line of four fixed fields. At the 52-column sidebar that row
  stopped SIX columns short of the pane — a 36-column stamp floating in a 45-column field — so
  the right edge was never reached and the ages did not line up to be compared, while a depth-2
  child elided `autopilot-docs` to `autopilot-d…` with those columns sitting empty two fields to
  its right.
- **Rejected** — a band over one content line (it reads as a stripe with air on both sides) and
  a band carrying into the gap (it touches the next session). Leaving the state line out of
  `row_hits` was also wrong: a click on the half of the row carrying the state, cadence and age
  selected nothing, which reads as a list that is not clickable rather than a line that is not a
  row.
- **Consequence** — only the age is admitted against the room left; the state word and the tier
  tag are never shed, which gives the line a floor far under any sidebar the layout hands it.
  The engine yields its columns to the age, because the age changes every tick and the engine
  never does. The cadence is drawn only when `pmd_drives_row`, since a heartbeat on a Standard
  row promises a wake nothing will send. The band and `row_hits` cover both content lines and
  not the blank. `sessions_full_height` must agree item for item. Accepted cost: in the stacked
  tier four sessions no longer fit at 24 rows and the list scrolls — an attention row and the
  selection are still never scrolled out of sight.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

