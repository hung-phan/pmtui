---
id: TASK-271
title: >-
  2027-01-01 — the scheduler's columns were unreadable, and the state cell was
  not a label
status: Done
assignee: []
created_date: '2027-01-02T11:05:32Z'
labels:
  - journal
dependencies: []
ordinal: 271000
workflow_history:
  - at: '2027-01-02T11:05:33Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Second report on the same view, with captures this time: the list on and the list off, plus "i
don't see any highlight or label" and "it is extremely hard to see". Both of yesterday's entries on
this view fixed the STATE cell and never looked at the columns around it.

The header and a disabled row's NEXT/WHEN were `attention::text_dim()` — the palette's quietest
token with `Modifier::DIM` on top. On the reporter's terminal neither was visible. `overlay_dim()`
already exists because the identical stacking measures 1.0:1 on a raised surface; nobody had
noticed the page has the same problem.

Three fixes, none of them a hue: `column_head()` (ink + `BOLD`) for the header, `text_quiet()`
(ink + `DIM`) for a column that recedes but must still be read, and `state_label()` — `● on` /
`○ off` — so the state has a shape. My own first plan was to hue the cells, and yesterday's entry
had already measured `live` at 1.42:1 and `muted` at 1.44:1 worst case against the ink's 3.64. That
is twice the obvious fix for this view has been a colour the palette cannot carry.

Verified from `tmux capture-pane -e`: the header is now `ESC[1m`+`#cdd6f4` where it was `#7f849c`
+`ESC[2m`; columns hold at 140/86/85/78/70 after the state cell grew 3→5. New test reads the
buffer's cells and fails on the reverted style.
→ `docs/decisions.md`, "a column a reader cannot find is not a column".
<!-- SECTION:FINAL_SUMMARY:END -->
