---
id: TASK-70
title: >-
  2026-12-09 — four review risks: a value meaning "could not read" was being
  read as a fact
status: Done
assignee: []
created_date: '2027-01-02T11:02:08Z'
labels:
  - journal
dependencies: []
ordinal: 70000
workflow_history:
  - at: '2027-01-02T11:02:09Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `job_engine::stops`' two dialog paths keep the stop when the capture comes back
EMPTY (a nonzero tmux exit maps to `Ok("")`); `tmux::real::submit_proven` is a new pure predicate
that refuses to call an empty capture proof of a codex submit; `spawn::list_receipt_ids` sorts
before it caps, with `MAX_RECEIPTS_SCANNED` as the separate work bound; and a duplicate host label
refuses a delegated verb instead of resolving it with `find`. Those four backlog rows are ticked.

**Then a review found the label fix closed ONE of FIVE consumers** while this entry and the
decision claimed the verb was safe — and the one it left open was `s`, which carries prose a human
typed (`plan_send` routes a remote target before every local gate, so it never passes through
`remote_target`). `RemoteFleet::host_by_label` is now the one resolver for all five: the delegated
verbs, the composer and `--answer`, `Enter`'s attach, the preview, and `message_cli`. The same
review found the empty-capture mistake in a third place (`dialog_advice`, which told the human the
prompt had changed when it had not), that my new doc comment had swallowed
`codex_draft_visible`'s, that the scan cap moved the receipt non-determinism out 16× rather than
removing it, and that fix #1 had shipped with no test at all.

**Why** — first batch off the recovered backlog, picked because each breaks a rule the repo already
states. Two of them lose or fake something a human cares about: an empty capture read as "the
prompt changed" DISCARDED THE HUMAN'S ANSWER, and an empty capture read as "nothing in the
composer" reported a codex send as submitted when its bytes never went — against the invariant
that a failed proof is exit 1. The label one is the worst in consequence: `d` on a remote row is
`--remove --yes` over there, so a shared label closed a session on a machine nobody pointed at.

**Evidence** — each red on revert, including the two `stops.rs` branches that had no test when I
first claimed it. The label tests are sharpest: with the guard disabled they print the `--pause`
and `--message 'h'` argv that crossed to the FIRST host. `submit_proven` was extracted precisely
so the empty arm has a unit test — the proof lived inside a method only real tmux could reach,
which is why an unreadable capture passed for proof as long as it did. 1311 lib + 1493 bin tests,
clippy `-D warnings`, fmt, repo contract. NOT yet run: real-tmux and the coverage gate.

**Follow-ups** — 15 backlog rows left (8 risk, 4 quality, 3 nit).
<!-- SECTION:FINAL_SUMMARY:END -->
