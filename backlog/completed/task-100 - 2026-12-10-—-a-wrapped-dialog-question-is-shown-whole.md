---
id: TASK-100
title: 2026-12-10 — a wrapped dialog question is shown whole
status: Done
assignee: []
created_date: '2027-01-02T11:02:38Z'
labels:
  - journal
dependencies: []
ordinal: 100000
workflow_history:
  - at: '2027-01-02T11:02:39Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed**
- `PaneDialog::display_question()` in `src/tmux/dialog.rs`, used by `park_dialog`, the fallback
  stop and the decider-skip audit.
- SPEC §7 states the rule and its one exception.
- The backlog row is narrowed to what remains: the decider's consult and the "Asked" line.

**Why** — a wrapped question reached the human as its last row.

**Evidence**
- An independent review found that the first rule glued chip rows, banners and unrelated prose
  onto the question. It now joins only rows that read as one sentence.
- Six new tests. The stop, older-build and mid-sentence-capital tests each fail on a revert. A
  second review found the mid-sentence partial join. fmt, clippy and
  `cargo test` pass.
- A real pmd on a scratch registry parked a hand-drawn wrapped `publish` dialog with its whole
  question, and the dashboard drew it.
- NOT run here: coverage and the ignored real-tmux suite; CI runs both.

**Follow-ups** — the decider's consult and the "Asked" line, with a new decider-bench case.
<!-- SECTION:FINAL_SUMMARY:END -->
