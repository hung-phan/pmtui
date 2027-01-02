---
id: decision-55
title: >-
  The stacked tier reserves preview rows, and the `preview` rule yields to
  content
date: '2027-01-02T10:55:00Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — two parts, because one was not enough. `stacked_sessions_height` reserves
  `STACKED_PREVIEW_ROWS = 11` for the preview instead of 7, floored by `STACKED_LIST_MIN_ROWS = 5`
  so the list always keeps a header and both lines of one session. AND the `preview` rule is not
  drawn when its region has only one row: the row goes to the transcript, because a label with
  nothing under it says less than one line of the agent's output.
- **Evidence** — 7 is EXACTLY the preview's chrome (two borders, head, `current`, its own rule, the
  stops rule, one stop), so the transcript got zero rows and the rule labelled an empty region. The
  list is greedy to its full height, so the floor is what a long list actually leaves: on a
  twelve-session fleet at 80 columns, the preview got **7** rows and no transcript at 80x24 — and
  the same **7** at 80x40, so sixteen extra terminal rows bought the pane nothing. Only at 80x60,
  tall enough for the whole list, did it reach 19. After: list 15→11 and preview 7→11 at 80x24,
  list 31→27 and preview 7→11 at 80x40, 80x60 unchanged at list 39 / preview 19.
- **What the floor does NOT promise** — four content rows. It was chosen against a two-row head and
  the head is variable: a forked, human-attached row with a wrapped `status` has a FOUR-row head
  (badge, `fork`, `current`, `next`), and then 11 rows yield ONE transcript row at 80x24, and zero
  at 80x14 and 80x15 — where an independent review measured the original defect coming straight
  back. That is why the rule yields as well: no fixed floor can promise content at every height and
  head shape, so the honest guarantee is that the pane never labels a section it cannot show.
- **Rejected** — the rule fix ALONE, which was the first thing I sized: it stops the pane lying
  without ever showing content. The floor ALONE, which the review disproved at 80x14. And scaling
  the floor as `max(11, body_h / 3)`: it is NOT equivalent, which an earlier draft of this entry
  claimed — the two diverge from `body_h = 36` upward, including at 80x40, where `/3` would buy a
  fourth transcript row. It is rejected for being harder to reason about at the heights that hurt
  (they agree at and below 80x37), not for being identical.
- **Consequence, and the judgement in it** — the content rows are paid for out of the list, one
  session fewer in the 50..96 column band, and the split still favours the list: at 80x40 the list
  takes 27 rows to the preview's 11. The case for it is that the pane's own code calls the log "the
  point of the pane". Whether the tier should divide spare height proportionally instead is a
  separate decision wanting its own measurement.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

