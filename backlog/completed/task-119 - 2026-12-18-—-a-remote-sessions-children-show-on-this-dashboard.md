---
id: TASK-119
title: 2026-12-18 — a remote session's children show on this dashboard
status: Done
assignee: []
created_date: '2027-01-02T11:02:57Z'
labels:
  - journal
dependencies: []
ordinal: 119000
workflow_history:
  - at: '2027-01-02T11:02:58Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — new read verb `pmtui session --jobs`; the fleet poll appends a host's job rows
after its listing, bounded in the reader, and an older host reads as no jobs. A far job nests under
its parent. `s`, `m`, `r` and `f` refuse a job row up front and hide their chips; `a` on a far job
names its host.

**Why** — the user saw no child of a remote session until they opened pmtui on that host. First
of the two gaps the devbox session filed in PR #145; the other (pmd as spawn broker) is its own.

**Evidence** — unit tests for the verb, the parser's bounds and skew, the dedup, the view, and each
refusal and chip. Live: a scratch "far" registry reached through a fake ssh, and a dashboard on a
second scratch registry, showed `kid-1` under `conductor @far`; `m`, `r`, `f` and `s` on it each
answered "kid-1 is a job"; the parent's composer still opened. An independent review found one bug, fixed:
a failed jobs read wiped the far child rows for that poll; it now keeps the last ones.
<!-- SECTION:FINAL_SUMMARY:END -->
