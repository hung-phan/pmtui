---
id: TASK-240
title: 2026-12-31 — the Scheduler's folder row completes on a remote box
status: Done
assignee: []
created_date: '2027-01-02T11:05:00Z'
labels:
  - journal
dependencies: []
ordinal: 240000
workflow_history:
  - at: '2027-01-02T11:05:01Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `tend_far_dir_completion` tends the Scheduler form as well as the create
overlay, through one `far_completing_form` accessor; a SPEC rule for the Scheduler form's Folder
row.

**Why** — reported from use: no completion at all for a task aimed at a remote box, normal
completion for a local one. Naming a host suppresses local completion by design, and the far ask
that was meant to replace it only ran for the create overlay.

**Evidence** — `the_schedule_form_on_a_far_host_offers_that_hosts_directories` FAILS with the
accessor's Schedule arm removed and passes with it (verified both ways), asserting the ghost, the
candidate path and the `'--complete-dir' '/srv/far/pro'` that reached the host. 12 far-completion
tests green. Audited the other two `CreateForm` holders: `UiMode::ConfirmCreateDir` has no folder
row to complete.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
