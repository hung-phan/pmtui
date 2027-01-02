---
id: decision-177
title: 2026-12-18 — the help overlay wraps a description instead of cutting it
date: '2027-01-02T10:57:17Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `help_lines` wraps a binding's description (`stops::wrap_all`) onto continuation
  rows indented under the description column. Each wrapped row is its own `Line`, so one line is
  still one screen row and the scroll maths are unchanged; the terminal never wraps.
- **Why** — found using the product at 80x24: `?`, the one place every key is explained, cut most
  long descriptions with `…`, dropping the part that mattered — `p` lost "m starts autopilot again",
  `a` lost "(cherry-pick; confirms first)". Reading it whole also exposed a stale line: `i` said
  "^X rescinds" where the key is `^X^R`.
- **Rejected** — a wider overlay (it already takes the frame at 80 columns); letting `Paragraph`
  wrap (the scroll position counts lines, and a wrapped line is several rows).
- **Consequence, found by review** — the row count now depends on WIDTH, so widening the terminal
  lowers the last scroll offset; `k` and `PgUp` stepped back from the stale stored offset and moved
  nothing for several presses. They now clamp to the current maximum first. `r`'s help also read
  as if every restart cycles pmd; only an autopilot one does.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

