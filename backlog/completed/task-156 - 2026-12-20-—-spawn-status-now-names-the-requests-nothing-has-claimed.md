---
id: TASK-156
title: 2026-12-20 — spawn --status now names the requests nothing has claimed
status: Done
assignee: []
created_date: '2027-01-02T11:03:35Z'
labels:
  - journal
dependencies: []
ordinal: 156000
workflow_history:
  - at: '2027-01-02T11:03:36Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `ReceiptState::Unclaimed`, and `spawn_status::run_status` lists a request with no
receipt beside it. `docs/INTERFACES.md` documents the new state and the fields such an entry
carries, `docs/SPEC.md` requires the listing to name it, and `skills/pmtui-spawn/SKILL.md` tells an
agent to poll twice and then tell the human that no dashboard is running.

**Why** — the honesty half of the headless-broker row. Only a dashboard claims a request, so a host
whose dashboard is closed stages requests that nothing will start, and the listing answered
`children: []` the whole time because it enumerated RECEIPT ids alone. A parent reads that as "you
never asked".

**Evidence** — six tests, each mutation-verified against the one thing it binds; the fixtures stage
a request through the REAL dispatch path with no broker, which is how the state actually arises.
Verified against the real binary too: a staged request with no dashboard anywhere now lists as
`unclaimed` with its title, kind and `created_at`, where `--status` answered `children: []`.

**A REVIEW FOUND TWO SEVERE DEFECTS IN THE FIRST VERSION, and both came from the same root — putting
the state in `ReceiptState` made it DESERIALIZABLE.** `proves_staged` reads any state that is not
`claimed` as proof a row was already staged, so a receipt file carrying `"state":"unclaimed"` made
the broker refuse its request permanently; `read_receipt` now refuses such a file as unreadable,
which is what it was before the state existed. And because receipts are tombstones that are never
removed, taking receipts first meant that past 256 of them a waiting request never appeared again —
the fix self-disabled on exactly the projects it was for. The unclaimed entries are collected first
now. A third finding: de-duplicating against the PARSED receipts reported an unreadable receipt as
`unclaimed`, a positive claim beside a child that may be running; the check is the file's presence.

**I also withdrew a claim this entry made.** It credited the exhaustive matches with naming every
reader of the new variant. They named three. Five more absorbed it silently — `is_final`,
`is_job_terminal`, `answered`, `job_state_word` and `proves_staged` — and the last was the severe
one. An exhaustive match lists the readers that MATCH, not the readers that READ. Separately,
`every_receipt_state_has_a_plain_status_word` was a hand-kept 11-pair literal that silently covered
11 of 12 states while its name said EVERY; it now asserts its own length against
`ReceiptState::ALL`, which is what `ErrorCode::ALL`'s doc says that list is for.

**Follow-ups** — the broker half of that backlog row stands, and is still NOT SMALL for the reason
the row gives. This makes its gap visible rather than silent.
<!-- SECTION:FINAL_SUMMARY:END -->
