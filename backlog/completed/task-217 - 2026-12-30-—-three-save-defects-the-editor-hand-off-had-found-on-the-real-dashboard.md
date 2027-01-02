---
id: TASK-217
title: >-
  2026-12-30 — three save defects the editor hand-off had, found on the real
  dashboard
status: Done
assignee: []
created_date: '2027-01-02T11:04:36Z'
labels:
  - journal
dependencies: []
ordinal: 217000
workflow_history:
  - at: '2027-01-02T11:04:37Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — an editor save of the Task field runs the new `advise::flatten_to_one_line`
instead of `sanitize_control_bytes`, so lines join but interior spaces survive. A save that cleans
to nothing is reported as an empty save and keeps the draft. `scheduler::task_refusal` caps a task
at 4 KiB and is called by the form's Enter, the editor save and `pmtui schedule --task`. A save
that returns to a form that has since closed now says so instead of "task updated". The chosen
editor name is trimmed before it reaches `Command::new`.

**Why** — `pmtui-codex` reviewed `6b19287` on the real dashboard. A no-op save rewrote
`check "a  b"` to `check "a b"`; 70,000 bytes saved, then pmd spent the day and the broker refused
the request file; a buffer of one control byte reported success and emptied the draft.
→ `docs/decisions.md`, "composing a scheduled task must not rewrite the task".

**Evidence** — `cargo test` 3423 passed 0 failed (was 3419, four new tests). `cargo fmt --all --
--check` and `cargo clippy --all-targets -- -D warnings` clean. Six mutation checks, each killed by
one named test: flatten→sanitize, the empty-save guard, the cap in each of its two gates
separately, the trim, and the form-closed status. The real-tmux ignored leg ran 81 passed 0 failed
on `6b19287`, which is the tip these fixes sit on; it was NOT re-run after them, because nothing
here touches a terminal, a pane or a process.

**Follow-ups** — an editor command with arguments (`EDITOR="code --wait"`) is unsupported in all
five handoffs. Backlog row added; it wants a decision about shell splitting.
<!-- SECTION:FINAL_SUMMARY:END -->
