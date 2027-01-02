---
id: decision-168
title: >-
  2026-12-17 — the ownership comparison belongs to the listing, not the dispatch
  arm
date: '2027-01-02T10:57:06Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A second independent review, run on the commit before it became a pull request, found the first
review's own defect reproduced one step to the left.

- **Decision** — the `work.touched` ownership comparison moves to `pmtui-spawn` step 5, which
  documents `spawn --status`. Step 4's dispatch arm instead WARNS that its nested receipt omits an
  empty field. The checker's range is `git diff $(git merge-base HEAD <branch>)..<branch>`.
- **Why the comparison moved** — step 4 documents the DISPATCH form, whose JSON nests the receipt
  verbatim, so `work` there is `ReceiptWork` with `skip_serializing_if` on four of five fields. The
  instruction therefore hit a missing key on exactly the clean case — the same defect the
  `StatusWork` projection was added to fix. `tests/integration/spawn.rs` already proved it: that
  test asserts `work["uncommitted"].as_bool() == None` for the dispatch form. The listing, where
  every field really is present, was documented in step 5 and never mentioned `work` at all.
- **Why the range changed** — `<base>` was a placeholder a parent CANNOT substitute.
  `JobWorktree::base` lives on the ROW, which retirement removes; it reaches no receipt, no
  `StatusWork` and no JSON form. A checker told to diff `<base>..<branch>` would guess `main` or its
  own `HEAD`, and on a moved checkout grade the wrong range — on exactly the parts the section says
  a human will rely on. `merge-base` resolves in the checker's own worktree. A skill test pinned the
  placeholder, so the test moved with it.
- **Also corrected** — "Git refuses a branch already checked out" is true only while the author's
  worktree survives, which is the uncommitted case; a clean author's worktree is pruned at
  retirement while the branch remains. An uncommitted child records NO paths (`worktree::collect`
  reads commits), so an empty `touched` with `uncommitted` true proves nothing and the prose now
  says so. `work` is `null` outside a repository, so the coordinator's branch instruction carries
  that condition. A part given to a checker stays in `in_progress`, which is the placement rule two
  skills otherwise disagreed about.
- **Rejected** — claiming the listing is "bounded". `STATUS_TOUCHED_MAX` is a COUNT cap, and
  `src/spawn/files.rs` measured a count cap insufficient for this very field ("BYTES, NOT ENTRIES"),
  there being no per-entry clamp. It bounds the realistic case by 16×; the document's dominant term
  is 256 × `SUMMARY_MAX`, which this change does not touch. The source and `docs/INTERFACES.md` now
  say that rather than claiming a bound.
- **Evidence** — `StatusWork::from` takes `max(touched.len())` so a malformed receipt cannot report
  a total below the paths it lists, which is what the skill's "a total above the list length" rule
  reads. The unit test now carries a receipt already cut by `write_receipt`
  (`touched_total: Some(500)`), the composed-caps path that had no test, and an uncommitted-only
  child for the branch gate — the previous fixture paired `commit: None` with 40 paths, a shape
  `worktree::collect` cannot produce. The integration test asserts the commit with `assert_eq!`,
  like its neighbour, instead of a seven-character prefix. The `queued` wording is now asserted;
  before this a revert of that string left the suite green.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

