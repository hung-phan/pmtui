---
id: TASK-261
title: 2026-12-31 — the last inline write leaves the render thread
status: Done
assignee: []
created_date: '2027-01-02T11:05:21Z'
labels:
  - journal
dependencies: []
ordinal: 261000
workflow_history:
  - at: '2027-01-02T11:05:22Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`--answer`/`--stop` dispatches, and the inline write path is deleted with it: `delegate_for_id`,
`send_session_verb`, `session_write_in_flight` and `Delegation::Sent` are gone. Every far write now
leaves through one door and comes back through the drain.

The backlog called this the hard one, because the far reply "is READ BACK". That was wrong. The
remote arm of `submit_answer` ignores the `Delegation` it gets: the overlay closes on the keypress,
and the answer is resolved locally against the options the listing carried, because a remote row has
no local registry entry or ledger to read. The conversion is a one-line swap, and it fixed the same
`after_spawn` defect the create had — `send_session_verb` discarded it, so a lost reply read as
"could not reach" over a stop that may already have been written.

Three assertions had gone VACUOUS once every verb began naming its host: `!starts_with(DELEGATED)`
cannot fail against a status that starts with the host-named form. Two now assert
`nothing_in_flight(&app)` instead, which no wording change can hollow out.

→ `docs/decisions.md`, "the last inline write leaves the render thread".
<!-- SECTION:FINAL_SUMMARY:END -->
