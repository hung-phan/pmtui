---
id: decision-182
title: 2026-12-18 — a child lands its own commit
date: '2027-01-02T10:57:23Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — a job in its own worktree lands its finished, checked commit on the branch that was
  checked out in the project directory when it started, in the way that suits the repository. It
  keeps its commit as it is, lands only while that checkout is still on that branch with no tracked
  changes, never stashes, resets, cleans, forces, pushes or deletes a lock file, and otherwise leaves
  the commit on its branch and says so. The coordinator confirms a landing with
  `git merge-base --is-ancestor <work.commit> HEAD` and reports work that did not land. `a` refuses a
  commit already on the branch. This REVERSES "a done child is applied by cherry-pick, not `a`", earlier.
- **Why** — the human: "Merge doesn't belong to human. Child can focus on the task and do whatever is
  right", then chose "each child itself" over the conductor or a per-merge approval. The prompt is
  stated as a goal and its limits, not a git recipe, at the human's request ("generic and make
  sense"). Measured on a scratch conductor with two parallel children: both landed, the second
  rebased onto the first. That rebase put the first child's files in the second's `work.touched`
  (`base..HEAD`), which would trip the coordinator's ownership check — hence "keep your commit as it
  is". The target branch is named at launch so a later `git switch` in the checkout is not a target.
- **Rejected** — the conductor as the one integrator (no race, but not what the human chose); the
  conductor merging after a per-branch merge stop (the human back in every merge); a prescribed
  `git merge --no-edit` recipe (the human asked for a generic prompt).
- **Measured** — a Codex job (codex 0.179, `--sandbox workspace-write`) landed too: a scratch
  conductor sent one `--agent codex` child, which committed `mul` and fast-forwarded `main` in the
  parent checkout, files and all, with a clean status after. No sandbox widening was needed.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

