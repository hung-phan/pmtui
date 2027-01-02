---
id: decision-166
title: >-
  2026-12-17 — the listing projects its own work block, and an earlier entry was
  wrong twice
date: '2027-01-02T10:57:04Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Answers "the child listing carries what the child produced" (earlier), which an independent review
falsified in two places. Both claims were about shape, and both were checked against a real
`spawn --status --json` run rather than against the diff.

- **Decision** — the listing carries `spawn_status::StatusWork`, not the receipt's `ReceiptWork`.
  Every inner field is always serialized, and `touched` is cut to `STATUS_TOUCHED_MAX` (16) with
  `touched_total` carrying the REAL count. The plain line names a branch only when `commit` is
  `Some`.
- **Why the first claim was wrong** — that earlier entry rejected `skip_serializing_if` on the outer
  `work` field "so a parent's parse never branches on shape", while `ReceiptWork` carries
  `skip_serializing_if` on FOUR of its five fields (`src/spawn/receipt.rs`). Embedding it verbatim
  emitted `"work": {"branch": "…"}` for a child that committed nothing and strayed nowhere, so the
  shipped instruction "Compare `work.touched` with the ownership you named" hit a MISSING KEY on
  exactly the clean case: `jq` yields nothing and a Python `d["work"]["touched"]` raises
  `KeyError`. Rejecting the skip one level up while shipping four of them one level down is not a
  contract.
- **Why the second claim was wrong** — the plain line's comment said the branch is "absent when the
  child committed nothing". `spawn_harvest.rs` sets `work` from `job_worktree(row).map(…)` with no
  reference to `commit`, so `work` is `Some` whenever the job had a worktree at all. The listing
  printed `done kid "a part" on pm/nothing-committed`, asserting an address for work that is not on
  that branch. `commit` is the field that answers "did it commit".
- **Why the bound** — the same entry said `fit_receipt` "already keeps it bounded, so the listing
  needs no cap of its own". `fit_receipt` bounds ONE receipt as a file the dashboard reads. This
  listing is up to `MAX_RECEIPTS_LISTED` (256) receipts in ONE document a coordinator reads on
  EVERY wake, and receipts are tombstones that are never removed, so a long-lived session reaches
  that cap. Worst case 256 × 64 KiB ≈ 16 MiB; realistic repo-heavy case ≈ 3 MiB, against ~1.1 MiB
  for the `SUMMARY_MAX`-clamped field it used to be. The house pattern is `session --audit`: cap
  the list, report the real total.
- **Evidence** — `status_bounds_touched_and_names_a_branch_only_when_something_is_on_it` fails on a
  revert of either the cap or the commit gate. `status_carries_the_kind_and_the_work_the_dashboard_
  observed` now asserts every inner field with `contains_key`, because serde_json's `Index` answers
  `Null` for a MISSING key — the original assertion passed against a build that omitted the field
  and proved nothing, and that test was named as this property's evidence.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

