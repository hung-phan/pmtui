---
id: TASK-152
title: 2026-12-20 — a sibling count was built, measured and reverted
status: Done
assignee: []
created_date: '2027-01-02T11:03:30Z'
labels:
  - journal
dependencies: []
ordinal: 152000
workflow_history:
  - at: '2027-01-02T11:03:31Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — nothing in the product. `project_situation` still quotes `summary` alone. This
entry records a change that was written, reviewed, measured and taken back out.

**Why** — I added "(and N more decisions in the same escalation)" to each history line. A review
measured it against the compiled projection with 16 short two-stop records: the old history was 1,877
bytes and carried an older line, "Continue on staging only."; with the suffixes it crossed the
2,048-byte budget and that line disappeared. Live open stops are appended after the history, so they
can be pushed out as well. No verdict benefit was ever demonstrated — two batches with the same first
question and size render identically, and the decider is already told to verify the current choice
itself. My "the decider believed less had been handled" was a hypothesis I never measured.

**Evidence** — the revert restores 57 passing `supervisor` tests, including both pre-existing
`project_situation` tests. The formatting test went out with the change it pinned.

MY BACKLOG ROW FOR THIS WAS WRONG TWICE, both times mine. First it implied the other questions could
be rendered from `DecisionRecord.asked`, which holds fingerprints. Then my correction over-reached:
the text is absent from `DecisionRecord`, not from the product — per-stop decider runs carry question
and options, capped, and the audit and decision UI render them. They have no stable join back to a
`DecisionRecord`, so the route is a write-time display excerpt if a need is ever shown, not a join.

**Follow-ups** — see `docs/decisions.md`, "a bare count is not worth a byte of the decider's budget",
for the shape to build if a decider need is demonstrated.
<!-- SECTION:FINAL_SUMMARY:END -->
