---
id: TASK-232
title: 2026-12-30 — five more surfaces stop blaming an update for a dead link
status: Done
assignee: []
created_date: '2027-01-02T11:04:52Z'
labels:
  - journal
dependencies: []
ordinal: 232000
workflow_history:
  - at: '2027-01-02T11:04:53Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `remote::fleet::no_document_reason(code)` answers "no document, why" once, and
six sites in `message_cli.rs` and `app/remote_ops.rs` call it instead of naming both readings.

**Why** — #255 fixed this on the Scheduler surface only. Found while reading `session --message` for
the next async conversion, which is the better outcome of that reading than the conversion was.

**Evidence** — `cargo test` green; the new test fails with the clause forced. My first pass LEFT A
DUPLICATE: the method kept its own copy because my edit's search string did not match and the replace
silently did nothing, so the create path read the copy and the mutation check passed. Caught, deduped,
re-checked. Twice now a Python replace without a count assertion has edited nothing and said ok.

**Follow-ups** — `session --message` is still inline and is the conversion this reading interrupted;
a duplicate there types two turns into a live agent.
<!-- SECTION:FINAL_SUMMARY:END -->
