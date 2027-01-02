---
id: TASK-264
title: >-
  2026-12-31 — the scheduler's off state is a label now, and measuring it
  changed the design twice
status: Done
assignee: []
created_date: '2027-01-02T11:05:24Z'
labels:
  - journal
dependencies: []
ordinal: 264000
workflow_history:
  - at: '2027-01-02T11:05:25Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
On the user's report that the colours were "not good" when a task is turned off.

The whole row took one `text_dim()` style, so the one row they had deliberately changed became the
hardest text on the page to read, and `off` said "unimportant" when it means "this will never fire".
NEXT also showed an occurrence for a rule that cannot fire. Now the state cell is its own span with a
muted filled chip, the task and folder keep ordinary ink, only the schedule columns dim, and NEXT
shows an em dash.

Measuring it changed the design twice. Hueing the ENABLED label looked symmetric and is worse —
across all 39 themes `theme::live()` as text falls to 1.42:1 on `gruvbox-light`, where ordinary ink
holds 3.64:1 everywhere — so only the exceptional state is coloured. And I nearly dropped the chip
too, reading its 3.00:1 on a selected row against a 4.5 bar; the product's own shipped chips measure
1.14 to 1.80 by that metric, and the figure that matters for a REVERSED chip is the field against the
glyphs showing through, 7.37:1 unselected. The bar was mine, not the codebase's.

Rendered under real tmux at 120x20 before and after, not only asserted. The tests read buffer CELLS,
and must index by cell rather than `str::find`: a byte offset lands several columns past its glyph on
a line carrying box-drawing and em-dash characters, which made my first assertion pass against
anything.

→ `docs/decisions.md`, "a disabled task is a label, not faded text".
<!-- SECTION:FINAL_SUMMARY:END -->
