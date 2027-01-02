---
id: TASK-161
title: >-
  2026-12-21 — four defects a real two-socket review found, and the rule that
  answers all four
status: Done
assignee: []
created_date: '2027-01-02T11:03:40Z'
labels:
  - journal
dependencies: []
ordinal: 161000
workflow_history:
  - at: '2027-01-02T11:03:41Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — one resolver (`endpoint_of`, reached as `launch_endpoint` or `row_endpoint`),
`receipt_is_about` for identity, `SpawnChild.endpoint` carrying `Endpoint` rather than a socket
string, `Endpoint::of_row` / `from_recorded`, `CancelStep` so the cancel can act on the attested
server inside one borrow, `foreign_removal_refusal` in `session_ops`, and the deletion of
`row_socket` and `alive_at_foreign_endpoint`.

**Why** — `pmtui-codex` ran five real two-socket handovers on isolated registries and reproduced
four defects in the previous entry's work: removal killed a NAMESAKE on the wrong server and called
it success; the final receipt still stamped our own socket, so `Ready/A` became `Done/B`; a legacy
row with a genuine receipt naming A was answered `ended_without_result` naming B while the child
worked; and the harvest asked our server first, so a namesake here masked a finished child there.
`row_socket` was the common cause — it ignored the receipt, so it could ERASE the only record of
where a child was. My "removal fails in the safe direction" claim was simply wrong.

**Evidence** — five mutations, each reddening exactly one test: dropping the removal refusal;
falling back to our own socket in the retirement arm; the same in the cancel arm (these two fail
DIFFERENT tests, which is what proves the arms are pinned separately); stamping the final receipt
with our socket; and dropping the identity check. Nine new or rewritten tests. Suite serially, and
the real-tmux `--ignored` suite: 77 passed before this change, re-run after.

**Follow-ups** — the admission census, and the three tests the host-port spec names that still do
not exist. A legacy row no receipt can place is now never retired automatically, by design.
<!-- SECTION:FINAL_SUMMARY:END -->
