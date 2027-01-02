---
id: TASK-9
title: '2026-12-04 — Restructured the docs: AGENTS.md is development guidance again'
status: Done
assignee: []
created_date: '2027-01-02T11:01:07Z'
labels:
  - journal
dependencies: []
ordinal: 9000
workflow_history:
  - at: '2027-01-02T11:01:08Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `AGENTS.md` slimmed to how to develop this project plus the gotchas that bite
during development. The decision rationale it had accumulated — why a boundary is where it is, what
was measured, what was tried and reverted — moved to `docs/decisions.md`. This journal started.

**Why** — `AGENTS.md` is read before every change, so it has to be the shortest useful thing. It had
grown into a decision log: paragraphs of rationale for choices nobody was about to revisit, which
pushed the development instructions far down the file and made the whole thing expensive to read.
Three files, three jobs: `AGENTS.md` for developing, `docs/decisions.md` for why, this file for when.

**Evidence** — docs-only change. `cargo fmt --all -- --check` clean; no source touched, so no
behavior to test. The three-way split is itself the thing to check by reading, not by running.

**Follow-ups** — Keep the split honest: the next change that adds rationale to `AGENTS.md` should
land it in `docs/decisions.md` instead. Nothing enforces that mechanically.

---
<!-- SECTION:FINAL_SUMMARY:END -->
