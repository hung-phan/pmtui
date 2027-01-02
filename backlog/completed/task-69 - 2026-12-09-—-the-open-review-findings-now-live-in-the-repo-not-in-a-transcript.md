---
id: TASK-69
title: >-
  2026-12-09 — the open review findings now live in the repo, not in a
  transcript
status: Done
assignee: []
created_date: '2027-01-02T11:02:07Z'
labels:
  - journal
dependencies: []
ordinal: 69000
workflow_history:
  - at: '2027-01-02T11:02:08Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/review-backlog.md` holds all 24 confirmed findings from the 2026-12-08
whole-repo review with their claim, their "why it survives" evidence and their proposed fix, the
five fixed ones ticked, plus the 5 the skeptic REJECTED so nobody re-derives them. `AGENTS.md`'s
documentation table names the file.

**Why** — two journal entries said the other 19 were "still open and listed in its own output",
and that output was the workflow's return value: it does not survive a session. I went looking for
the backlog to start on it and could not enumerate it from my own context — the follow-up existed
as a claim and not as a thing. The data was recoverable this time from
`subagents/workflows/wf_*/journal.jsonl`, which is luck rather than a plan.

**Evidence** — 24 rows in the file, counted; the section counts (5 bug, 12 risk, 4 quality, 3 nit)
add up and match the review's own totals.
<!-- SECTION:FINAL_SUMMARY:END -->
