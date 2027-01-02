---
id: TASK-235
title: 2026-12-30 — the Scheduler form's labels are visible in every theme
status: Done
assignee: []
created_date: '2027-01-02T11:04:55Z'
labels:
  - journal
dependencies: []
ordinal: 235000
workflow_history:
  - at: '2027-01-02T11:04:56Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/attention.rs` gains `overlay_dim()`, used by the Scheduler's form and delete
dialog, the one-line and multi-line prompts, the empty hosts list, the composer's placeholder, the
theme picker's dark/light note, the switcher's match count and the Answer overlay's scroll hint.

**Why** — in `tokyo-night-moon` the form's `Host`, `Folder`, `Time` and `Task` labels and its
`HH:MM` hint were the same colour as the form. Reported by a person on 0.5.0.

**Evidence** — contrast measured over all 39 themes (figures in the decision entry). A new test fails
on the old styles. An independent review found
the last three. Clippy, fmt, audit and both script suites ok. `cargo test` on macOS: 2 failures, the same 2 as unmodified main, because
the tests compare a `/var` temp path with its `/private/var` form or need it to fit the row. The
real-tmux suite and coverage are CI's.

**Follow-ups** — two Scheduler tests fail on macOS: `an_edited_task_returns_to_the_form_flattened_…`
and `the_form_draws_the_ghost_…`.
<!-- SECTION:FINAL_SUMMARY:END -->
