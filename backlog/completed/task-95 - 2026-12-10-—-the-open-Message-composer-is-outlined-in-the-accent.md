---
id: TASK-95
title: 2026-12-10 — the open Message composer is outlined in the accent
status: Done
assignee: []
created_date: '2027-01-02T11:02:33Z'
labels:
  - journal
dependencies: []
ordinal: 95000
workflow_history:
  - at: '2027-01-02T11:02:34Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/bin/pmtui/render/sending.rs`: the open composer's border is
`theme::accent()`, and the dormant shelf stays `theme::rule()`. There is a test in `tests/send.rs`,
and SPEC "Messages and Prose Fields" has the new rule.

**Why** — the human could not see that the band had focus while typing.

**Evidence** — the new test fails with the change reverted. fmt, clippy and `cargo test` pass. A
real pmtui under tmux showed the border going from grey to the accent on `s`. NOT run here: the
coverage and ignored real-tmux suites; CI runs them.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
