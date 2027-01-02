---
id: TASK-5
title: 2026-12-04 — Remote multi-host support
status: Done
assignee: []
created_date: '2027-01-02T11:01:03Z'
labels:
  - journal
dependencies: []
ordinal: 5000
workflow_history:
  - at: '2027-01-02T11:01:04Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — New `src/remote/`: `host.rs` (command lines and quoting), `fleet.rs` (polling),
`view.rs` (a remote listing to a dashboard row). Remote sessions appear as ordinary rows, grouped
by urgency like local ones, carrying an `@host` chip. `Enter` ssh-attaches. Lifecycle actions refuse
and NAME the host rather than acting on the wrong machine.

**Why** — Work runs on more than one machine, and a dashboard that shows only the local fleet makes
the human keep a second mental list.

**Evidence** — Verified live against a real dev-dsk from a Mac: all 10 remote sessions rendered.
Grouping and the `@host` chip read correctly in the sessions pane. Lifecycle refusals are the
conservative half on purpose — remote attach is read-and-attach only, so no remote state is written
by this change.

**Follow-ups** — Remote lifecycle actions (pause, restart, remove) are refused, not implemented.
Polling cadence is fixed, not adaptive to a slow host.

---
<!-- SECTION:FINAL_SUMMARY:END -->
