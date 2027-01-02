---
id: TASK-227
title: 2026-12-30 — a dropped ssh stops pretending to be an old build
status: Done
assignee: []
created_date: '2027-01-02T11:04:47Z'
labels:
  - journal
dependencies: []
ordinal: 227000
workflow_history:
  - at: '2027-01-02T11:04:48Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `Answer::ssh_itself_failed` in `src/remote/fleet.rs` names the 255-or-signal
reading once, and `app/schedule.rs`'s delegated write splits its unparseable-answer arm on it. A cut
link now tells the reader the change may or may not have landed and to read the list again.

**Why** — the far pmtui host cut ssh on a real fleet with a wrapper that touched only schedule
writes. Every cut advised a pmtui update for a network fault, and never said the write had probably
landed — which it had, in 7 of the 8 `kill -9` creates it checked before retrying. The retry was
always safe: one entry every time, so `--op-id` and `--expect` both hold under a dropped reply.

**Evidence** — `cargo test` green; the ssh-failure arm removed makes
`an_older_far_pmtui_and_an_unreachable_one_are_both_reported_and_neither_is_a_success` fail. That
test is why this lasted: it asserted only the older-build half while its own doc comment claimed
both halves, so the ssh half had never been run. Full gates below.

**Follow-ups** — the far host's defect E (a stalled write freezing the keys, measured at 40.2 s) is
the existing backlog row "a delegated schedule write blocks the dashboard"; I added the measurement
to it rather than opening a duplicate, and it agreed independently that the write must not get a
deadline. A retried edit whose first attempt landed is refused in words that blame another writer —
new backlog row, because what `--expect` is for needs deciding first.
<!-- SECTION:FINAL_SUMMARY:END -->
