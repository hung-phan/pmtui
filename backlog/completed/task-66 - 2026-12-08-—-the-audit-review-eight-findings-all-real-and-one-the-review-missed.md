---
id: TASK-66
title: >-
  2026-12-08 — the audit review: eight findings, all real, and one the review
  missed
status: Done
assignee: []
created_date: '2027-01-02T11:02:04Z'
labels:
  - journal
dependencies: []
ordinal: 66000
workflow_history:
  - at: '2027-01-02T11:02:05Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `AuditSource` carries the host the MODE captured and both titles use it;
`decisions_seen` is keyed on `RowKey`; `--audit` moved into `session_ops::audit`, behind
`require_session`, so it refuses a job row; `parse_remote_audit` truncates every list it reads;
`fetch_remote_audit` says "or could not be reached" again; the Decisions tab reports a cut instead
of a ratio of two different populations; the queue names its real total; `remote_audit` is dropped
when the overlay closes; and the Turns tab got the same "no longer lists this session" header.

**Why** — an independent reviewer read the branch before I committed it and found eight defects.
Two were the `(host, id)` family the rule file exists to stop, in a window a human is READING:
`AuditSource.view` is `None` as soon as the row leaves the listing, so the title lost `@devbox`
while the body kept drawing devbox's decisions, and the watermark cache was keyed by id alone.

**What I found while fixing it** — the ledger ALREADY caps every one of these lists (50 runs, 8
queued, 64 turns, 100 events), so `AUDIT_MAX = 100` can never cut on the writer side. The writer's
bound is a ceiling; the one that does work is the reader's, because the answer comes from another
machine's `pmtui`. Documented as such rather than left reading like a routine truncation.

**Evidence** — 1487 bin tests, 38 view tests, clippy `-D warnings`, fmt, repo contract. The
host-naming test COUNTS the chip and is red on revert (`Audit · alpha` over devbox's rows). The
projection fixture now gives every list a DIFFERENT length, because a field reading another list's
source compiled and passed the whole suite while they all matched. And the finding-1 state was
reproduced on screen: with the overlay open, the stub host was made to list nothing, and the title
held `@devbox` while the header explained itself.

**Follow-ups** — the real-tmux suite and the coverage gate, then a second review pass over these
fixes before the PR.
<!-- SECTION:FINAL_SUMMARY:END -->
