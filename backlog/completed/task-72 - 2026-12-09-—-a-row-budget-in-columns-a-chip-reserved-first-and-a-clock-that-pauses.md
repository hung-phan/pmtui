---
id: TASK-72
title: >-
  2026-12-09 — a row budget in columns, a chip reserved first, and a clock that
  pauses
status: Done
assignee: []
created_date: '2027-01-02T11:02:10Z'
labels:
  - journal
dependencies: []
ordinal: 72000
workflow_history:
  - at: '2027-01-02T11:02:11Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `wrap_clamped` measures its row budget in COLUMNS over grapheme clusters; the
`/` switcher reserves the host chip before truncating the identity; `report_debt_backstop`
subtracts a credit banked when a human detaches. Three more backlog rows ticked.

**Why** — the wrap overflowed by one cell per double-width glyph and ratatui clipped the overflow,
so those characters appeared on NO row. The chip was reserved out of the ROOT's budget alone, so a
long label and id pushed it off the end — the one field telling two machines' namesakes apart. And
the report-debt ceiling was the only harness clock the human-present gate did not pause, so an
attach longer than the ceiling made the dashboard accuse an agent of silence while a person sat in
its pane.

**What I got wrong on the way** — my first column loop dropped the whitespace break that sits
exactly ON the boundary (the char loop got it from scanning its slice inclusively), which cost
`"one two three"` at width 7 its `"one two"` first row. The test that was already there caught it,
which is the argument for not rewriting a loop without one. And one of my new expectations asked a
6-column tail to fit in 5 columns — my arithmetic, not a bug.

**Evidence** — each red on revert: the wrap fails with `row "日本" is 4 columns in a 2-column
budget`, and the clock test fails on the sweep after the detach while still proving the backstop
fires afterwards, so it is paused and not disabled. 1324 lib + 1502 bin, clippy `-D warnings`, fmt.
NOT yet run: real-tmux and the coverage gate, which CI does on the PR.

**Then a review found the credit was worse than the bug.** It was lifetime-cumulative while the
debt clock restarts at every nudge, so every attach pmd ever saw postponed every FUTURE ceiling —
the backstop DISABLED rather than paused, which this entry and the test both denied (the test
never crossed a second nudge). It is keyed to its own `nudged_at` now, PERSISTED beside the clock
it offsets (an in-memory credit is lost on a restart while `nudged_at` survives, so the ceiling
would fire early — my "conservative direction" claim was backwards), and banked in `tick` before
anything copies the ledger, because my first attempt wrote it mid-tick and every credit was
overwritten by a later save. The same review measured the wrap stall I had only reasoned about:
`wrap_clamped("日本語", 1, 4)` answered `["", "", "", "…"]`.

**Follow-ups** — 9 backlog rows left: 4 quality, 3 nit, and the 2 risks I have not taken
(`remote/fleet.rs`'s own read bound, `advise/preflight.rs`'s acronym boundary).
<!-- SECTION:FINAL_SUMMARY:END -->
