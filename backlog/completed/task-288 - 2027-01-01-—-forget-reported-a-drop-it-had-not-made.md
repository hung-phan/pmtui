---
id: TASK-288
title: 2027-01-01 — forget reported a drop it had not made
status: Done
assignee: []
created_date: '2027-01-02T11:05:49Z'
labels:
  - journal
dependencies: []
ordinal: 288000
workflow_history:
  - at: '2027-01-02T11:05:50Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Found by `pmtui-codex` reading the MERGED code, a review round that usually does not happen. The
`retain` that drops the row returns `()`, so `forget` answered `Ok` whatever it did, and a guarded
forget whose row changed identity between the guard and the write reported "forgotten" about a row
still listed. It now counts inside the closure and refuses as `Stale`. `--expect-instance` also
needs a HELD lock now: an unguarded forget accepts an unlocked lease on purpose, but a guard cannot
promise a row held still while another writer is unrestrained.
→ `docs/decisions.md`, "a row is forgotten without a claim about its child".
<!-- SECTION:FINAL_SUMMARY:END -->
