---
id: TASK-118
title: 2026-12-17 — a dead child whose row is gone stops reading "running"
status: Done
assignee: []
created_date: '2027-01-02T11:02:56Z'
labels:
  - journal
dependencies: []
ordinal: 118000
workflow_history:
  - at: '2027-01-02T11:02:57Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `App::answer_orphan_receipts` (`app/spawn_harvest.rs`), run by the broker after
the harvest: a `ready` job receipt with no row, no in-flight broker job, past a 300s grace and with
a dead, unattached terminal is answered `outcome_unknown` once. SPEC, INTERFACES and a decision.

**Why** — a task from the devbox session: three receipts there read `ready` for 78 days with no
row, so a coordinator polling them would re-ask for ever.

**Evidence** — seven tests, each guard red when removed (see the decision). An independent review
found two registries sharing a parent's root could answer each other's live jobs; a receipt
claimed by another live process is now left alone, and tested.

**Follow-ups** — the backlog row stays for the devbox session to tick; it asked that the backlog
file not be edited here.
<!-- SECTION:FINAL_SUMMARY:END -->
