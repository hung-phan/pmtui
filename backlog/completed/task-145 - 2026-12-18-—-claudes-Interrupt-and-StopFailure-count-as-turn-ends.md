---
id: TASK-145
title: 2026-12-18 — claude's Interrupt and StopFailure count as turn ends
status: Done
assignee: []
created_date: '2027-01-02T11:03:23Z'
labels:
  - journal
dependencies: []
ordinal: 145000
workflow_history:
  - at: '2027-01-02T11:03:24Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/worker/launch.rs` registers claude's `StopFailure` hook beside `Stop` in
both `--settings` builds, and `Interrupt` only when `claude --version` (probed once per process, 3s
bound, skipped under cargo) is 2.1.335 or later. Each appends the existing turn-end byte. The
readers are unchanged.

**Why** — an Esc fires `Interrupt` and no `Stop`, so the nudged turn looked unfinished until the
stall backstop. A first version also recorded turn starts and background-task ends. A review found
that both holds regress real cases, so they were dropped. A first gate-less version showed a
blocking "Unknown hook event" dialog at every launch of claude 2.1.300, so `Interrupt` is now
version-gated (see decisions.md).

**Evidence** — live hook timelines (claude 2.1.351) and the 2.1.300 dialog, see decisions.md.
Tests: `src/worker/tests/turn_end_hooks.rs` (the version rule; the end events, with and without
`Interrupt`, on launch and fork, each run in `sh`) and `src/job_engine/tests/interrupt_end.rs`
(the real `Interrupt` hook command lifts the turn-in-progress hold). The ignored tmux suite and
the coverage gate were not run. The probe was not exercised end to end against a live claude.

**Follow-ups** — verify `StopFailure` on a live build.
<!-- SECTION:FINAL_SUMMARY:END -->
