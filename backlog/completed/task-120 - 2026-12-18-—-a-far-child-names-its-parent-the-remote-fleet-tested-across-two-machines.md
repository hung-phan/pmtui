---
id: TASK-120
title: >-
  2026-12-18 — a far child names its parent; the remote fleet tested across two
  machines
status: Done
assignee: []
created_date: '2027-01-02T11:02:58Z'
labels:
  - journal
dependencies: []
ordinal: 120000
workflow_history:
  - at: '2027-01-02T11:02:59Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — a far child's `spawned from` line shows its parent's label (`remote_view_in`),
not its id. A finished job row, local or far, says "the job is over" instead of "Enter resumes",
hides its `Resume` chip, and refuses `Enter` up front.

**Cross-host, the real feature** — the devbox session built main into its scratch fleet and left
one dirty child (`xh-parent-2`). From here the child showed nested under `xh-parent @devbox`,
`spawned from xh-parent`; that is #147 working across two machines. The same look found the
"paused · Enter resumes" lie on it. A clean child retires the moment it reports, so only a dirty or
running one can ever be seen from another machine — measured by the devbox session.

**Evidence** — a unit test, and a live run from a scratch registry here against a scratch fleet
the devbox session made on the devbox (`/tmp/am-xh`, socket `am-xh`). That host's installed pmtui
predates `session --jobs` and answered `usage_error`; the dashboard listed its session with no
error and no stale mark, which is the version-skew path working for real.

**Not a bug** — "Enter on a paused remote Autopilot row should pass `--start-pmd`" was on the list
since #138. `session_ops::pause` turns Autopilot off before it disables the row, so a resume is
always a Standard launch and needs no pmd. Dropped.

**Follow-ups** — `tests::takeover::takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock`
fails only inside the full local suite (6/6 alone, green on CI), and did so before today's work.
<!-- SECTION:FINAL_SUMMARY:END -->
