---
id: TASK-246
title: 2026-12-31 — the Scheduler is findable, and its zone flag is documented
status: Done
assignee: []
created_date: '2027-01-02T11:05:06Z'
labels:
  - journal
dependencies: []
ordinal: 246000
workflow_history:
  - at: '2027-01-02T11:05:07Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/GUIDE.md`: the Scheduler is a top-level section with a contents entry
instead of a `###` nested under "Watch your sessions" (the heading TEXT is unchanged, so every
existing `#the-scheduler-view-3` link still resolves). `docs/INTERFACES.md`: `--tz-offset` in the
usage block and its own rule. `schedule_cli`: `--tz-offset` without `--at` is now exit 2.

**Why** — reported: "I think we forgot the guide for scheduler". The section existed, but it was
invisible in the contents, filed under watching when scheduling is not watching. And `--tz-offset`
shipped in #279 documented in GUIDE and SPEC but NOT in INTERFACES, which is the file that owns
command surfaces — a straight miss.

**Evidence** — writing the rule down exposed that the flag was silently IGNORED without `--at`,
which would let a caller believe they set a zone that nothing applied. That is the inconsistency
`--stop`, `--launched-on` and `--expect-instance` all avoid by refusing, so this refuses too, with
a test for both halves.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
