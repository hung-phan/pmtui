---
id: TASK-81
title: >-
  2026-12-09 — a wrapped dialog is not seen as a dialog, and tmux already
  answers it
status: Done
assignee: []
created_date: '2027-01-02T11:02:19Z'
labels:
  - journal
dependencies: []
ordinal: 81000
workflow_history:
  - at: '2027-01-02T11:02:20Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — no code. A backlog row that said "unfixable here, possibly not worth it" now
carries a measured mechanism and a scoped fix.

**Why** — the row claimed a marker split across two pane rows is invisible to the hard floor. The
real failure is bigger: `classify_dialog` requires `question.ends_with('?')`, and a wrapped
question's FIRST row does not end in `?`, so the dialog is not recognised as a question at all —
and the continuation row does end in `?`, so the scan can take that fragment as the question with
the marker stranded in the head it discarded.

**Evidence** — measured on tmux 3.8 with a 40-column pane. `capture-pane -p` returns
`Shall I run the dangerous delete of the` and a separate ` rows?`; `capture-pane -p -J` returns the
question whole. tmux has the authoritative answer and the row's own "unfixable" was wrong. So was
my first guess: I had assumed this needed a far pane's width the dashboard lacks, but the floor runs
in pmd against LOCAL panes.

**Why it is not a flag flip** — `capture_tail`'s output is shared. `classify_dialog` has five
callers, each passing a capture it obtained itself, and some of those captures also feed rendering;
the preview must NOT be joined, because it draws pane rows and a remote pane has to be wrapped
rather than truncated. Joining also changes line COUNTS, which `DIALOG_TAIL_LINES`,
`DIALOG_MAX_QUESTION_GAP` and the option parsing depend on, and `-J` preserves trailing spaces,
which `dialog_option_text` wants re-checking against. The row names all five call sites so the next
pass does not re-derive them.

**Follow-ups** — 8 rows.

---
<!-- SECTION:FINAL_SUMMARY:END -->
