---
id: TASK-110
title: >-
  2026-12-15 — a remote Autopilot session no longer waits for someone to start
  pmd there
status: Done
assignee: []
created_date: '2027-01-02T11:02:48Z'
labels:
  - journal
dependencies: []
ordinal: 110000
workflow_history:
  - at: '2027-01-02T11:02:49Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `pmtui session --start-pmd` (with `--create`, `--tier autopilot`, `--restart`);
the dashboard passes it from `n` (Autopilot), `m` and `r` on a remote row. The pmd ensure and
spawn are shared in `daemonctl.rs`.

**Why** — reported: a session created on Autopilot on another host did not start until the user
went to that host, because nothing there started pmd.

**Evidence** — CLI tests counting starts through an injected start; remote-gate tests on the argv;
a real far-side create on scratch with a fake `claude` left a detached `pmd` running and the pane
launched. NOT checked over a real ssh session (see the decision's Limit).

An independent review found the create started pmd before validating, and that an older far
pmtui would refuse the flag and break `m` and `r`; the start now follows the create, the dashboard
re-sends without the flag on that refusal, and both have tests.

**Follow-ups** — `Enter` (resume) on a paused remote Autopilot row does not pass `--start-pmd`.
<!-- SECTION:FINAL_SUMMARY:END -->
