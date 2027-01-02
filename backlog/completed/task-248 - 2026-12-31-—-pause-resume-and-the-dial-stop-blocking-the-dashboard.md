---
id: TASK-248
title: 2026-12-31 — pause, resume and the dial stop blocking the dashboard
status: Done
assignee: []
created_date: '2027-01-02T11:05:08Z'
labels:
  - journal
dependencies: []
ordinal: 248000
workflow_history:
  - at: '2027-01-02T11:05:09Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `App::dispatch_if_remote`, and `--pause` (`app/lifecycle.rs`), `--resume`
(`app/enter.rs`) and `--tier` (`app/autopilot.rs`) now use it. Each caller only asked `is_remote()`,
so none branched on success.

**Why** — these three ran inline, so a keypress aimed at a slow host stalled the whole dashboard for
up to ssh's `ConnectTimeout`: measured at 40 s on a real far host, with `Esc` taking effect 40.2 s
after `Enter`. They are the keys a person actually presses on a far row.

**Evidence** — the new test drives the REAL entry points with the writes held and asserts nothing
reached the wire. A first version called `dispatch_for_id` directly and PASSED with `--pause` put
back on the inline path, which is the trap: it tested the dispatcher, already converted, rather than
the conversion. Each of the three was then mutated back and killed a test.

**Follow-ups** — one doubt recorded rather than resolved: `p_on_a_paused_remote_row_resumes_it_too`
survived the `--resume` mutation, which it could only do by taking the pause path instead. Its
sibling covers the conversion, so nothing is uncovered; what may be wrong is a test's name.
→ `docs/review-backlog.md`.
<!-- SECTION:FINAL_SUMMARY:END -->
