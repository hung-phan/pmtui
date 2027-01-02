---
id: TASK-6
title: 2026-12-04 — Fixed a `SessionSummary` round-trip bug (pre-existing)
status: Done
assignee: []
created_date: '2027-01-02T11:01:04Z'
labels:
  - journal
dependencies: []
ordinal: 6000
workflow_history:
  - at: '2027-01-02T11:01:05Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `next_action` in `src/view/summary.rs` had `skip_serializing_if` with no
matching `serde(default)`. Added the default.

**Why** — Whenever a session's hint was empty the field was omitted from the JSON, and the same
type then refused to deserialize its own output: `pmtui message --list --json` printed a document
it could not itself parse. This broke ANY deserializing consumer, not only the remote feature that
found it.

**Evidence** — Caught while building the remote listing path, which deserializes `SessionSummary`
from a remote `message --list --json`. Round-trip now holds with the field absent. Pre-existing bug,
not introduced by this session's work.

**Follow-ups** — Every other `skip_serializing_if` on a published type deserves the same audit;
only this one was checked.

---
<!-- SECTION:FINAL_SUMMARY:END -->
