---
id: TASK-247
title: 2026-12-31 — the backlog was overstating what is broken
status: Done
assignee: []
created_date: '2027-01-02T11:05:07Z'
labels:
  - journal
dependencies: []
ordinal: 247000
workflow_history:
  - at: '2027-01-02T11:05:08Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the "scheduler across hosts" row in `docs/review-backlog.md` now says what is
true of the code.

**Why** — it still claimed `session --message` off the render thread was "SPECIFIED, not written"
and described the dashboard freezing on every delegated keypress. The first shipped in #263 with
every clause of that specification implemented; the second is now true of four verbs rather than
all of them. A backlog that overstates what is broken sends the next reader at phantom work, and it
cost me a re-derivation today before I checked the code.

**Evidence** — audited each call site: eight verbs reach `dispatch_for_id`/`deliver_remote` and
`session_write_in_flight` gates them per far session; `--pause` (`app/lifecycle.rs:24`), `--resume`
(`app/enter.rs:66`), `--tier` (`app/autopilot.rs:40`) and `--remove` (`app/lifecycle.rs:579`) still
reach `delegate_for_id`, which runs inline.

**Follow-ups** — the row now records WHY `--remove` converts last: its caller branches on the answer
to decide whether the row's draft goes, and `Delegation::Dispatched` deliberately clears nothing, so
the draft decision has to move into the drain. The create slot stays unbuilt and is named as such.
<!-- SECTION:FINAL_SUMMARY:END -->
