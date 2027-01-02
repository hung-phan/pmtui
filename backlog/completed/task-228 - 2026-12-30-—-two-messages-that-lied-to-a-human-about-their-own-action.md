---
id: TASK-228
title: 2026-12-30 — two messages that lied to a human about their own action
status: Done
assignee: []
created_date: '2027-01-02T11:04:48Z'
labels:
  - journal
dependencies: []
ordinal: 228000
workflow_history:
  - at: '2027-01-02T11:04:49Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the remove confirmation reads this row's liveness from the current frame and
stops claiming a kill when there is no agent to kill. `schedule --edit` answers a repeated edit with
`already there` instead of refusing it as stale, by comparing what the caller MEANT to write against
what is on disk before it compares against the expectation.

**Why** — both came out of the far host's testing. The confirmation's line was always "The agent is
still live", even on a row drawn `offline`; the edit's refusal blamed another writer for the
caller's own landed write after a cut ssh.

**Evidence** — `cargo test` green. Each fix removed kills exactly its own test. The confirmation's
one warning had NO test on either line before this, which is why it could be wrong for so long; the
new test asserts both arms and that both still say what is deleted. Full gates below.

**Follow-ups** — `--delete` deliberately keeps its refusal: a retried delete finds the entry absent,
and absence cannot tell a landed delete from a typo'd id. The last row from this batch, the inline
delegated write that freezes the keys for the length of an ssh stall, is untouched — it is a change
to every delegated verb, not to the scheduler.
<!-- SECTION:FINAL_SUMMARY:END -->
