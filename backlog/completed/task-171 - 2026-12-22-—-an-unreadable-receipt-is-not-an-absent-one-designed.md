---
id: TASK-171
title: 2026-12-22 — an unreadable receipt is not an absent one (designed)
status: Done
assignee: []
created_date: '2027-01-02T11:03:50Z'
labels:
  - journal
dependencies: []
ordinal: 171000
workflow_history:
  - at: '2027-01-02T11:03:51Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — nothing in the code yet. `docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`
records a design that took four rounds with `pmtui-codex`, because it is bigger than a backlog row and
I was about to build the wrong version of it twice.

**What it is for** — a spawn receipt crosses VERSIONS, and its three enums are closed, so a value a
reader has never heard of fails to deserialize the whole file. Nine call sites then read that `Err` as
"there is no receipt" — and two of them LAUNCH: discovery queues the request as fresh, and
`settle_without_row` with `claim` goes into `self.claim(job)` and re-stages. A second child, for work
the first already did. No new wire format is needed to reach it: a truncated file does it today.

**What I had wrong** — I was going to put `#[serde(other)]` into `ReceiptState`, which loses the
original spelling AND puts a reader's concern into the job lifecycle type; and I offered a choice
between "unfinished" and "final" when neither is a safe representation of a state this build cannot
interpret. The disposition is a READ-SIDE type, and the hold is re-read on the frame that ACTS rather
than the one that enqueues — `step_spawns` runs discovery once and then advances a queue taken from
memory, so a discovery-only hold cannot stop an item already in it.

**Follow-ups** — build it to the acceptance list in the spec, which includes two cases I would not
have written: a future NON-terminal state, and the discovery-to-launch gap with a byte-identical
receipt assertion.
<!-- SECTION:FINAL_SUMMARY:END -->
