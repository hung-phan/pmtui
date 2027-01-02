---
id: TASK-88
title: >-
  2026-12-09 — The preview head gets a width budget, and my first shed order was
  wrong
status: Done
assignee: []
created_date: '2027-01-02T11:02:26Z'
labels:
  - journal
dependencies: []
ordinal: 88000
workflow_history:
  - at: '2027-01-02T11:02:27Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `render/preview/head.rs`: the identity line now admits each optional fact
against the columns left (`admits`), offering the mode first, then the waiting age, the decision
count, the engine and the cadence; `clip_to_width` clips whatever still overflows so the cut ends
in `…`. The waiting age and count became two spans. Four tests in `tests/preview.rs`.

**Why** — the line had no budget: it went straight into `Line::from`, so ratatui clipped it at the
pane border, mid-word, with nothing to say anything was lost. Found by using the dashboard rather
than by reading the code (#107 recorded the measurements).

**Evidence** — `scripts/pmtui-dogfood.sh` before: `… · claude · autopil` at 120 and
`… · ⧗ waiting 3m · 1 decisio` at 100. After: `· ⧗ waiting 3m · 1 decision · autopilot` at 120,
`· ⧗ waiting 3m · autopilot` at 100, nothing cut at 80. Full `--bin pmtui` unit suite green.

**I got the shed order wrong, and a review caught it.** Admission is greedy, so the order facts
are offered in IS the priority order. My first version offered the age and the count before the
mode while the comment directly above claimed the mode "outranks all four". Measured at 110
columns, that admitted `2 decisions` (14 columns) and then refused both the mode (12) and the
engine (9), leaving 8 columns unused — so the mode was still invisible at exactly the widths the
budget existed to fix, and the whole unit suite passed under either order. The same review found
that `clip_to_width`'s CALL SITE was unguarded (deleting it left 1515 tests green — only the
helper was tested) and that one of my two assertions was vacuous against the old code: at that
width the old code never reached the cadence either, so asserting its absence proved nothing. All
three are fixed; the order now has its own test at 110 and the call site one at 50 with a remote
host. This is the second time in two changes that the subagent review found a real defect in work
I had already convinced myself was done.

**Follow-ups** — `src/remote/fleet.rs:116` (the preview map never evicts, ~160 KB) and
`render/preview/log.rs:187` (per-frame re-parse, 31 µs) are still the open backlog rows, both
small by their own measurements. The `text_cols` caveat stands: all of these widths come from
`TestBackend`, and a terminal that draws `◐ · ⧗` two cells wide budgets differently.
<!-- SECTION:FINAL_SUMMARY:END -->
