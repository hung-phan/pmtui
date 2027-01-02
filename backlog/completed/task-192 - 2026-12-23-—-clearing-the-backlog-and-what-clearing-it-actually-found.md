---
id: TASK-192
title: 2026-12-23 — clearing the backlog, and what clearing it actually found
status: Done
assignee: []
created_date: '2027-01-02T11:04:11Z'
labels:
  - journal
dependencies: []
ordinal: 192000
workflow_history:
  - at: '2027-01-02T11:04:12Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The human asked for every open row fixed and validated in ONE PR. This entry is the batch. Branch
`fix/clear-the-backlog`. Backlog 26 -> 14 so far.

**The headline is a LIVE defect the human reported, not a backlog row.** "When I am on autopilot,
claude sends me something to input, but the autopilot decider doesn't work on it." `pmd.log` had the
answer: `start-up`'s decider was LATCHED OFF after "3 consults in a row were unusable", and the three
refusals were three DIFFERENT questions, one of which the decider correctly declined as human-owned.
`SUPERVISOR_MAX_REFUSALS` was never scoped to one decision despite its own doc saying it was.
→ `docs/decisions.md`, "three right refusals are not a broken decider".

**What landed, mine**

- The refusal streak keys on the consult question; `pmd doctor` reports a latched row with its reason.
- The poison pause no longer says "(corrupt state?)" about a ledger a NEWER pmd wrote — measured on
  this session's own row with `human_held_for`.
- `PaneDialog::floor_text`: the authority floor takes the UNION of both wrap joins, so a mid-word
  wrap cannot hide a marker. The row had assumed pane width was the only way out.
- `reap_consult`, and three operator-facing strings that were false.

**What landed, from five subagents in isolated worktrees** — each verified here before merging, and
each asked to report a refutation as a valid outcome:

- 20 ETXTBSY sites (not the row's 29) share the library's exec guard by `#[path]`, not a third copy.
- `terminate` asks the listing when tmux names no target, so a live-but-EMPTY server is an absence
  rather than a failure. I reproduced the tmux measurement myself; it needs `exit-empty off`, which
  the row did not know.
- One of three "silence-collapsing readers" guarded, two REFUTED: `child_terminal_running` has one
  caller, and `activity.rs` never held the code its line number named.
- The `remote::tests::fleet` flake row was already fixed by #206 twelve days after the row was
  written. Closed on dated `git log -S` evidence, not on its 110 clean runs.

**The finding that changes how this file should be read.** Six of the twelve rows closed in this batch
needed NO code: four were already fixed and nobody deleted them, and two were decisions whose every
mechanical route the row itself had already refuted. `docs/review-backlog.md` says "tick and delete";
that has been neglected, so a third of the "backlog" was bookkeeping debt. Before measuring or fixing
a row, check whether its own text already says FIXED, and check `git log -S` for its mechanism.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -D
warnings` (0), `cargo test` (1410 lib + 1738 bin + 38 + 20, 0 failed), `cargo audit`,
`tests/install_sh_test.sh`, `tests/repo_contract_test.sh` all green on the integrated tree. Real-tmux
and coverage are the two that must run on the FINAL integrated tree and had only been run per-worktree
when this was written.

**Follow-ups** — a latched decider still has no reset path (its own row). On an unanswered socket a
child's parent still gets a final `outcome_unknown` rather than a retry; only the sentence is true now.
`AlreadyGone` does not compare server identity. All three need a fourth `ServerAnswer` variant shared
by every reader of the type.

---
<!-- SECTION:FINAL_SUMMARY:END -->
