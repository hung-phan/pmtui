---
id: TASK-8
title: 2026-12-04 — Closed a lost-update race in `Registry::update`
status: Done
assignee: []
created_date: '2027-01-02T11:01:06Z'
labels:
  - journal
dependencies: []
ordinal: 8000
workflow_history:
  - at: '2027-01-02T11:01:07Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `Registry::update` now holds a write lease
(`lease::registry_write_lock_path`) across its read-modify-write. A CONTENDED lock refuses the
update; an unlockable lock path proceeds unlocked.

**Why** — `update` read the registry, changed one row, and wrote the whole file back. Two
concurrent writers each wrote a file built from a snapshot taken before the other's write, so one
row's change was silently lost. With remote hosts and per-host polling there are now more writers,
not fewer.

**Evidence** — Measured before the fix: 12 concurrent row updates, 10 survived. After: 12 of 12.
Refusing on contention rather than proceeding is deliberate — proceeding unlocked is exactly the
data-loss path, and a refused update is retryable. Learned along the way that a non-blocking
`flock` with a fixed retry delay is UNFAIR: roughly one waiter won per round, so 12 writers blew a
200ms budget entirely. The retry schedule is now 100 attempts at 20ms.

**Follow-ups** — The unlockable-path fallback (proceed unlocked) is untested against a real
read-only directory; it is the "better than refusing to work at all" branch.

---
<!-- SECTION:FINAL_SUMMARY:END -->
