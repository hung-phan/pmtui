---
id: TASK-178
title: 2026-12-22 — the refusal nobody could read now names all three losses
status: Done
assignee: []
created_date: '2027-01-02T11:03:57Z'
labels:
  - journal
dependencies: []
ordinal: 178000
workflow_history:
  - at: '2027-01-02T11:03:58Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `reach_for_removal`'s unplaceable-row refusal (`src/bin/pmtui/session_ops.rs`)
is rewritten, and `remove_refuses_a_launched_row_that_records_no_server`
(`src/bin/pmtui/tests/session_ops.rs`) asserts each of the three losses and the leading id.
Behaviour is unchanged: the refusal still refuses, and nothing is killed or deleted.

**Why** — an independent audit found the sentence overclaimed one loss and omitted two, and reading
it myself found a third problem: it lands in `self.status`, which truncates, so at 80 columns a
person saw "nothing records which tmux server alpha was launched on. Ending a ter" and reached no
consequence at all. Full reasoning in `docs/decisions.md`, "a refusal names every loss it prevents,
and leads with the id".

**Evidence** — the audit was briefed differently from every other review this window: it got the
call path and was explicitly NOT given my conclusion, because `/delegate-and-verify` says not to
hand a reviewer one and I had been doing exactly that. It came back with two consequences I had not
found — the state purge, and the `cancelled` receipt whose `is_job_terminal` makes the wrong answer
durable — alongside the overclaim I had found. Each verified afterwards against `receipt.rs` and the
fixture before any edit.

Two mutations run, each killed by exactly one named assertion: replacing the receipt clause with
"do nothing else" failed `the refusal must name "answer its parent as cancelled here"`, and moving
the id back to mid-sentence failed `the refusal must lead with the id`. Gates: `cargo fmt --check`
clean, `cargo clippy --all-targets -D warnings` clean, `cargo test` 3171 passed 0 failed. This run
captured failure NAMES rather than counts, after last wake's single unreproduced failure went
unidentified because the grep took counts.

**Follow-ups** — the dead end itself is unchanged and still open: a row nothing can clear. The forget
verb that would close it is marked NOT BUILDABLE behind five gates. The audit also re-confirmed two
existing backlog rows it was not asked about — `terminate`'s ignored result, and no test anywhere
asserting that a CLEAN worktree is deleted by `remove`, so the old message's central claim was
untested in both directions.
<!-- SECTION:FINAL_SUMMARY:END -->
