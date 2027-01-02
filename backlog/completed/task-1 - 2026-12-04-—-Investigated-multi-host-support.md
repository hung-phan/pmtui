---
id: TASK-1
title: 2026-12-04 — Investigated multi-host support
status: Done
assignee: []
created_date: '2027-01-02T10:53:51Z'
labels:
  - journal
dependencies: []
ordinal: 1000
workflow_history:
  - at: '2027-01-02T10:53:52Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — Nothing in the tree. This was the investigation that shaped the remote work.

**Why** — Before building anything, establish what the reconnect and monitor story actually is, and
whether a dashboard can be driven across hosts at all.

**Evidence** — Established that pmtui's reconnect/monitor story is plain ssh; herdr's own docs
recommend the same, so there is no custom transport to build or maintain. Verified a dashboard
renders correctly over ssh inside an outer tmux. Measured that tmux NESTS across different sockets
with no `$TMUX` unsetting needed — the nesting guard that would otherwise be required does not
exist because the sockets differ.

**Follow-ups** — None; this fed directly into the remote entry above.

---
<!-- SECTION:FINAL_SUMMARY:END -->
