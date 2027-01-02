---
id: TASK-276
title: 2027-01-01 — a macOS test row that was half a product defect
status: Done
assignee: []
created_date: '2027-01-02T11:05:37Z'
labels:
  - journal
dependencies: []
ordinal: 276000
workflow_history:
  - at: '2027-01-02T11:05:38Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The row said two Scheduler tests fail on every macOS run and called both test bugs. One was:
`resolve_folder` canonicalizes every folder it stores, so comparing against a bare `dir.path()` is
wrong on a platform whose temp root is a symlink. Fixed by canonicalizing the expectation.

The other was the only thing reporting a real defect. Reproduced on Linux by nesting the folder
under the macOS shape: the Folder row ends `…/al…` and the completion ghost is absent entirely,
because `caret_view` fills whatever width it is given and the ghost was offered only what was left.
On any deep path that is nothing.

Both prescribed fixes are refuted. "Widen the frame" cannot work — the overlay is a fixed 72
columns. And my own first fix passed locally only because a short Linux temp path leaves room.

Worse, my first version of the TEST passed with the fix reverted, because `screen_text` joins every
cell with no newline: the whole screen is one line, so the candidate list satisfied an assertion
meant for the Folder row. It now reads the buffer row by row. That is also why the original test
used a 60-character window — without newlines it is the only way to bound a row.

I also emptied both journals during this change, with `open(p,'w')` inside a comprehension reading
the same path: the write truncates before the read. Caught by `wc -l`, reset to the commit before
it rather than patched on top, and redone as read-then-write. Nothing was pushed.
→ `docs/decisions.md`, "a completion nobody can see is not a completion".
<!-- SECTION:FINAL_SUMMARY:END -->
