---
id: TASK-204
title: 2026-12-23 — a peer audit of the backlog, which corrected me five times
status: Done
assignee: []
created_date: '2027-01-02T11:04:23Z'
labels:
  - journal
dependencies: []
ordinal: 204000
workflow_history:
  - at: '2027-01-02T11:04:24Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/review-backlog.md` only. Open rows 8 -> 6. `pmtui-codex` reviewed all eight
at `56b4544`; I checked its two strongest claims against the tree before accepting any of it, and
both held.

**One row CLOSED, and I had checked the wrong thing.** The wrong-socket handover row is fixed:
retirement resolves and probes the RECORDED endpoint (`spawn_harvest.rs:108`), cancel does the same
and binds its `TERM`/`KILL` there (`:463,:479`), and regression controls exist for foreign
retire/cancel (`tests/spawn_jobs.rs:3219,3442`). Registry-wide broker ownership is intentional, not
the defect. I had verified this row's CITATIONS were still accurate and concluded it held — codex
asked whether the defect still manifests, which is the better question and the one I skipped.

**Five corrections to my own text and claims:**
1. I said twice that two rows were flakes with no captured panic. The `job_scheduler` row HAS its
   failing assertion recorded, in the row itself. Only `turn_end_hooks` lacks one.
2. That same row states a load/macOS/late-pane diagnosis as FACT. The stub clears at
   `job_scheduler.rs:936` and CI never established that nudge text displaced the label; the
   diagnosis is now marked as hypothesis, and the second `autopilot_dial` failure it bundles is
   flagged for separating.
3. Row 89's `Liveness::Gone` is obsolete, and — worse — its own suggested fix is REFUTED: the orphan
   sweep takes `Ready` receipts only and excludes listed rows (`spawn_harvest.rs:219-230`), so it
   cannot reach a listed row at all. It is reclassified as a diagnosed retention limitation.
4. I implied `d` clears such a row. It does not: a silent identity-bearing launch is refused
   (`session_ops.rs:1023-1042`), and `--launched-on` fills a missing ADDRESS, never a missing server
   ANSWER.
5. My replacement claim on the arm64 row was still too strong. Five samples do not make fifteen
   minutes a documented allocator guarantee, and "a retry eventually wins" is a promise the row
   cannot make. It now reads as an external availability risk.

**Also** — the forgeable done-signal row moved to a new "accepted bounds" section, since its blast
radius is traced and journaled and there is nothing left to decide.

**What I broke while fixing it** — closing the wrong-socket row deleted the section header BELOW it,
filing the codex turn-gate row under "two dashboards on one registry". Caught by reading the
structure back and restored from `main`; the emptied section is removed.

---
<!-- SECTION:FINAL_SUMMARY:END -->
