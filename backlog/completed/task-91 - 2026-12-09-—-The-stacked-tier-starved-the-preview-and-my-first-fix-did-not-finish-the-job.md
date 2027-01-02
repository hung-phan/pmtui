---
id: TASK-91
title: >-
  2026-12-09 — The stacked tier starved the preview, and my first fix did not
  finish the job
status: Done
assignee: []
created_date: '2027-01-02T11:02:29Z'
labels:
  - journal
dependencies: []
ordinal: 91000
workflow_history:
  - at: '2027-01-02T11:02:30Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `stacked_sessions_height` reserves 11 rows for the preview instead of 7
(`STACKED_PREVIEW_ROWS`), floored by `STACKED_LIST_MIN_ROWS = 5`; and `preview_log_lines` drops the
`preview` rule when its region has only one row, giving that row to the transcript. Two tests in
`tests/chrome.rs`.

**Why** — found by using the dashboard at 80 columns. Seven rows is exactly the preview's chrome, so
the transcript got zero rows and the rule labelled an empty region.

**My first diagnosis was the symptom; my first fix was incomplete; the review caught both.** I
originally sized this as `preview/mod.rs`, where `tail_h` goes to zero and the rule draws anyway —
a one-line change that would have stopped the pane lying without ever showing content. Measuring
found the real cause one level up: the list is greedy to its full height, so the floor is what a
long list leaves. Then I raised the floor and called it done. An independent review built an
ordinary session — forked, human-attached, `status` long enough to wrap — whose head is FOUR rows
rather than two, and the original defect came straight back at 80x14 and 80x15. So BOTH parts were
needed, and the thing I dismissed as symptom-only is what makes the guarantee hold at every height.

**Evidence** — before: preview 7 rows and no transcript at 80x24, the same 7 at 80x40, 19 only at
80x60. After: list 15→11 and preview 7→11 at 80x24; list 31→27 and preview 7→11 at 80x40; 80x60
unchanged. The new sweep test goes red against the old floor AND against my floor-only attempt,
which is the result worth having. 1557 unit tests.

**Three more things the review found in my work.** My arithmetic test was a restatement of the
constant — it passed with the reserve set to 1000, which collapses the list to three rows at every
height — so it is gone, replaced by a height sweep with the tall head. Raising the floor alone
regressed terminal heights 13 to 16, taking the list to three rows: half a session, no state line,
no group header; `STACKED_LIST_MIN_ROWS` fixes that. And every preview-row figure in my first draft
of these entries was exactly one too high, because I computed the body as `height - 1` when the
status bar and the keybar each take a row.

**Also corrected** — this entry's earlier claim that `max(11, body_h / 3)` "measured identically at
every height in this tier" was false: they diverge from body 36 up, including at 80x40, one of the
three sizes I said I had measured.

**Follow-ups** — whether the tier should divide spare height proportionally rather than giving the
list everything above the floor. `tests/integration/ui_gallery.rs` had a comment saying the list
shows "four of twelve rows" at 80x24; it is three now, updated in this change. And the view-tab
tier still crowds the top bar's tally out between 84 and 120 columns.
<!-- SECTION:FINAL_SUMMARY:END -->
