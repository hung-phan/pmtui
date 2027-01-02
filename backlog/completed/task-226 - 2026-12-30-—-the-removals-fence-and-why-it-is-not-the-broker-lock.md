---
id: TASK-226
title: 2026-12-30 — the removal's fence, and why it is not the broker lock
status: Done
assignee: []
created_date: '2027-01-02T11:04:46Z'
labels:
  - journal
dependencies: []
ordinal: 226000
workflow_history:
  - at: '2027-01-02T11:04:47Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `session_ops::remove` takes the registry write lease before the read it acts on
and holds it across the kill and the deletions, passing it to `drop_row`; `retire` likewise. New
`WriteLease::is_locked` lets a destructive caller refuse a lease that holds no lock, while every
ordinary mutation keeps proceeding unlocked exactly as before. A leased read that finds a job the
hint missed refuses before any kill.

**Why** — the backlog row said "re-read under the lease and refuse on disagreement", which cannot
apply: in the branch that matters the lease is never taken. My replacement — take the broker lock
first — was refuted by `pmtui-codex` with an interleaving it reproduced on a scratch flock harness,
in which the broker lock never excludes the staging broker at all.

**Evidence** — `cargo test` 1894 passed / 0 failed on the bins, full gates below. Both new guards
are mutation-checked and each kills only its own test. I disagreed with one of codex's asks and did
not do it: `Registry::lease` keeps failing OPEN on an unopenable lock, because `docs/decisions.md`,
"Every registry mutation takes a write lease" records that as the chosen behaviour with the
fail-closed alternative explicitly rejected and the reason measured. The refusal moved to the
destructive caller instead.

**Follow-ups** — one test changed its mind rather than its wording: a contended registry now refuses
a removal with the terminal still ALIVE, where it used to kill the pane and then report "nothing was
changed". That is the point of the change, and the refusal is retryable.
<!-- SECTION:FINAL_SUMMARY:END -->
