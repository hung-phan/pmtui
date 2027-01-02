---
id: TASK-89
title: >-
  2026-12-09 — The top bar's tail was unbudgeted too, and its safety warning
  died first
status: Done
assignee: []
created_date: '2027-01-02T11:02:27Z'
labels:
  - journal
dependencies: []
ordinal: 89000
workflow_history:
  - at: '2027-01-02T11:02:28Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `render/preview/head.rs`'s `clip_to_width` is reused in
`render/status.rs`: everything after the daemon chip is now admitted against the columns the
top-right controls leave. A troubled host's warning is reserved before anything else and never
shed; the counts and socket name are admitted as a prefix of `running · stuck · idle · sock`. Two
tests in `tests/chrome.rs`; one anchor fixed in `tests/settings.rs`.

**Why** — found by looking at the captures from the preview-head work rather than by reading code.
The same defect class, on the most-read line of the screen: `top_controls` checks only that the
lead plus the controls fit, so the tail was truncated wherever the controls' left edge landed.

**Evidence** — before: at 120 columns `○ 5 idle` was already cut to `○ 5`, at 110 `● 5 running` to
`● 5 runn`, at 80 the running count was a bare `●` with no number. After, measured at six widths:
80/100/110 no tally, 120 `● 5 running`, 140 adds `○ 5 idle`, 160 adds the socket — monotonic, each
wider terminal a superset. With an unreachable host at 100 columns the whole tally yields and the
bar reads `pmd DOWN · devbox connec…`. 1553 unit tests, clippy clean.

**The ordering was the real bug, not the clipping.** The append order was running, stuck, idle,
sock, THEN the host warning — so the warning died first, ahead of a dim socket name, while
`docs/SPEC.md` already promised the top bar names an unreachable host and the warning's own comment
said a human must never act on a stale row. Two things I got wrong on the way and only caught by
measuring: ordering the warning first does not save it, because it is also the longest entry and
loses a race it is first in (it had to be reserved); and best-fit admission let ` · ○ 5 idle` (11
columns) in after `  · ● 5 running` (15) was refused, so a fleet with five sessions running read as
`pmd DOWN · ○ 5 idle` — a prefix, not a best fit, is what the three-part tally needs.

**The review found three more, all measured, all now fixed and tested.** It is the third change
running where the independent pass caught something real. (1) A STYLING REGRESSION I did not
intend: folding each entry's `  · ` into its own format string, which is what makes the budget
charge exactly what it draws, also folded in its style — so the dot before `✕ 2 stuck` came out
bold in the attention hue and the one before `● 5 running` green, where every separator on this
line had been dim. Nothing in 1553 tests could see it, so there is now a test that reads the cells.
(2) The reservation was unconditional but the delivery was not: with a need-you chip at 100 columns
it left two columns, spent the whole tally on them, and drew a bare `…` naming nobody — while the
SPEC sentence I added in the same change said that naming must reach every width. Below 14 columns
no warning is drawn, and the SPEC now says what the code does. (3) Only the FIRST troubled host was
really reserved; the rest were pushed and eaten by the clip, so three unreachable hosts read as
one. It names the first and counts the others now.

**It also caught two of my own measurements being off by one column** (the tail at 100 is 18, not
19; `  · ● 5 running` is 15, not 16 — `●` is East-Asian Ambiguous, so one column here), and that my
host-warning test sat one column from red at the bottom of its own passing range. Both corrected.
My first version of the new sweep also cost the suite 40 seconds; it runs the tier boundaries now,
not every second column, for the same verdict in 12.8s.

**Follow-ups** — between about 84 and 120 columns the labelled view tabs spend ~40 columns and
crowd the tally out entirely; `TAB_LABELS_W` predates this budget, so that tier wants its own
measurement. Separately, the 80x24 preview collapses its transcript region to zero rows under a
rule still labelled `preview`. And a parallel-test flake family that I then
MISDIAGNOSED here — see the correction entry above this one, dated the same day.
<!-- SECTION:FINAL_SUMMARY:END -->
