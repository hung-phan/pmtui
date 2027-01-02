---
id: TASK-179
title: 2026-12-22 — a test that would have passed for the wrong reason
status: Done
assignee: []
created_date: '2027-01-02T11:03:58Z'
labels:
  - journal
dependencies: []
ordinal: 179000
workflow_history:
  - at: '2027-01-02T11:03:59Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — one test,
`removing_a_job_with_a_clean_worktree_deletes_it_and_the_repository_forgets_it`
(`src/bin/pmtui/tests/spawn_jobs.rs`). No production code.

**Why** — the audit behind "the refusal nobody could read now names all three losses" (2026-12-22)
reported, as an aside nobody asked for, that NO test anywhere asserts a clean worktree is deleted by
`remove`. Checked and true: the three worktree-existence assertions in the tree cover a worktree that
could not be RECORDED, the dirty case that KEEPS, and an uncommitted outcome that keeps the ROW. The
destructive side — whose real-world failure, a removal pruning a running child's clean checkout, is
why that refusal exists at all — was described only by prose.

**Evidence** — the load-bearing assertion is "the repository forgot it", NOT `!wt.exists()`.
`git_worktree` puts the checkout INSIDE the session state dir, so the directory also disappears when
the state purge runs, and a filesystem-only test would pass whether or not `git worktree remove` ever
ran. That is not a guess; two mutations separate the two:

- Removing the prune entirely (`job_worktree(row).filter(|_| false)`) left `!wt.exists()` **passing**
  and failed ONLY `and the repository forgot it, which is what proves the prune ran`.
- Forcing `worktree::prune` to `bail` failed `and its clean worktree with it`.

So the first draft of this test would have passed for the wrong reason, and the mutation is what
showed it rather than a later review. Gates: `cargo fmt --check` clean,
`cargo clippy --all-targets -D warnings` clean, `cargo test` 1725 bin tests 0 failed with failure
NAMES captured, and the ignored real-tmux suite.

**A process note worth keeping.** This was first committed onto the previous change's branch, to
avoid two entries competing for the top of this file. That was the wrong trade: by the time it was
ready, that PR was fully green including coverage and real-tmux, so pushing would have discarded a
complete green run to save a conflict that merging first removes entirely. Merged first, branched
second, no conflict. Restoring the landed entry also mattered — the stash had re-applied this text
INSIDE it, which append-only forbids.

**Follow-ups** — `terminate`'s result is still ignored on the removal path, which neither this nor
the refusal change touches.
<!-- SECTION:FINAL_SUMMARY:END -->
