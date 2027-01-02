---
id: TASK-239
title: 2026-12-31 — restart and fork stop blocking the render thread
status: Done
assignee: []
created_date: '2027-01-02T11:04:59Z'
labels:
  - journal
dependencies: []
ordinal: 239000
workflow_history:
  - at: '2027-01-02T11:05:00Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `--restart` and `--fork` dispatch through `dispatch_for_id`;
`dispatch_session_verb` now goes through the shared `--start-pmd` fallback; a dead `Refused` arm in
`restart_agent` is gone.

**Why** — the last two verbs whose callers do not branch on the answer.

**Evidence** — converting `--restart` exposed that the dispatcher had NO `--start-pmd` retry: every
verb moved off the render thread before this had quietly lost it, and nothing noticed because none of
them carries the flag. Three mutations: skipping the fallback (killed), the dispatcher dropping the
skew suffix (killed by the same test), and removing the `Refused` arm — which SURVIVED, because
`is_remote()` already covers a refusal, so the arm was dead code and is deleted. 1934 bin tests.

**Follow-ups** — `remove` is the eleventh and is blocked on an attested identity over the wire, not
merely unscheduled.
<!-- SECTION:FINAL_SUMMARY:END -->
