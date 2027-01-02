---
id: TASK-175
title: 2026-12-22 — a held request now appears on screen
status: Done
assignee: []
created_date: '2027-01-02T11:03:54Z'
labels:
  - journal
dependencies: []
ordinal: 175000
workflow_history:
  - at: '2027-01-02T11:03:55Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `step_spawns`'s discovery loop counts the requests it holds on an unreadable
receipt and writes a status line for them, AFTER the `deferred` line so a hold outranks a slot wait.

**Why** — found by dogfooding the dashboard, not by reading code. A held request takes neither a
queue slot nor the `deferred` count, so its only trace was a `note_once` line that never repeats: a
person watching rows saw a request that simply never started, with nothing on screen saying why. The
`deferred` sentence would have been a lie for it in any case — it blames "children are already
running", and for a hold nothing is running.

**Why a hold wins the line** — a request waiting for a seat resolves itself when a child exits. A
hold does not resolve until a person upgrades pmtui or restores the receipt, so it is the condition
worth the one line there is.

**Evidence** — asserted in `a_receipt_from_a_newer_writer_is_held_rather_than_relaunched`, which
already drives three fixtures through the real broker; deleting the `held += 1` kills it. `clippy
--all-targets -D warnings` and the full suite green. The line is 63 characters, so it survives 80
columns.

**Follow-ups** — only the reporting of a job held AFTER it was already queued, which still has just
a `note_once` line. The budget half of that row is not a defect; see the next commit.
<!-- SECTION:FINAL_SUMMARY:END -->
