---
id: TASK-51
title: 2026-12-07 — the reply legs get the tests CI asked for
status: Done
assignee: []
created_date: '2027-01-02T11:01:49Z'
labels:
  - journal
dependencies: []
ordinal: 51000
workflow_history:
  - at: '2027-01-02T11:01:50Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — seven tests for `remote/fleet.rs`'s cross-host reply legs, through the `ssh_bin`
stub seam `fetch_document` already uses: a parsed answer, a NONZERO exit (only a zero exit is an
answer, the same rule the pane question follows), an unparseable or empty or key-less document, the
answer-size cap, the count cap, an ack confirmed only by the far side's own exit, and a missing
`ssh` binary.

**Why** — CI's coverage gate failed on exactly one file, `remote/fleet.rs`, at 84.3% regions /
91.9% functions / 85.8% lines. `fetch_outbox`, `ack_outbox` and the poll thread's two extra legs
had arrived with no tests at all.

**What this says about reading coverage locally** — my own run never flagged the file. AGENTS.md
warns that the absolute numbers are CI's rather than a laptop's, and this is what that costs in
practice: a ten-point gap is not the LLVM difference the note describes, so "my local run is clean"
was worth nothing here. CI is the authority and the only check that matters for this fix.
<!-- SECTION:FINAL_SUMMARY:END -->
