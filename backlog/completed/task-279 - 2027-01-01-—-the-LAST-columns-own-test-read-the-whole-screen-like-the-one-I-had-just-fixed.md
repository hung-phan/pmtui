---
id: TASK-279
title: >-
  2027-01-01 — the LAST column's own test read the whole screen, like the one I
  had just fixed
status: Done
assignee: []
created_date: '2027-01-02T11:05:40Z'
labels:
  - journal
dependencies: []
ordinal: 279000
workflow_history:
  - at: '2027-01-02T11:05:41Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Found while merging main into the macOS branch. #304's
`the_last_column_says_what_each_task_last_did_and_nothing_for_one_that_never_ran` asserted on
`screen.lines().find(...)` — and `screen_text` joins every cell with NO newline, so `lines()` yields
the whole screen and the em-dash check was satisfied by an em dash belonging to any other cell. The
same mistake I had diagnosed in the ghost test hours earlier, shipped in the very next PR.

It now reads the buffer row by row and adds the assertion that actually distinguishes: the
never-run row must not contain the other task's outcome. Stated honestly — the mutation I ran
(blank the cell) fails the OLD version too, so the strengthening is by construction rather than
demonstrated by a mutation only the new one catches.

The union driver earned itself on the same merge: both journals merged silently and only the real
code conflict in `schedule.rs` needed a human.
→ `docs/decisions.md`, "a completion nobody can see is not a completion".
<!-- SECTION:FINAL_SUMMARY:END -->
