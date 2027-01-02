---
id: TASK-130
title: 2026-12-18 — a child lands its own commit
status: Done
assignee: []
created_date: '2027-01-02T11:03:08Z'
labels:
  - journal
dependencies: []
ordinal: 130000
workflow_history:
  - at: '2027-01-02T11:03:09Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/spawn/prompt.rs`: a worktree job commits on its branch, then lands that
commit on the branch named at launch (`spawn::Landing`, `worktree::checked_out_branch`, recorded as
`LaunchRecord::land_target` so a relaunch keeps it), or is told
not to land on a detached checkout. `worktree::integrate` refuses a commit already on HEAD. Skills:
the coordinator's "You never integrate" became "Children land their own work"; pmtui-spawn's `done`
arm and checker section follow. SPEC, DESIGN, GUIDE and README no longer make the human the merge
queue. Reverses #158's advice.

**Why** — the human: "Merge doesn't belong to human", and chose each child landing itself.

**Evidence** — scratch conductor (claude, Autopilot, two parallel children `add` and `sub`): both
landed on the scratch repo's branch, `merge-base --is-ancestor` true for both receipts' commits. The
second child rebased onto the first, and its `work.touched` listed the first child's files; the
prompt now says to keep the commit as it is. An independent review found 7 issues (wrong-branch
landing, rewritten commits, dirty-checkout and lock-file traps, checker guidance, contradicting
docs); all addressed. A Codex child (codex 0.179, `workspace-write`) also landed, files and ref. Rerun with the final prompt:
the first child fast-forwarded, the second landed through a merge commit and kept its own commit,
and each receipt's `touched` held only its own two files. Unit: full `cargo test` green; real-tmux
`spawn` integration tests 10/10. Coverage not run locally (CI is authoritative).

**Follow-ups** — landed `pm/*` branches are never deleted (true before this change too); `a` still
shows on a listed row whose work already landed, and its confirm refuses.
<!-- SECTION:FINAL_SUMMARY:END -->
