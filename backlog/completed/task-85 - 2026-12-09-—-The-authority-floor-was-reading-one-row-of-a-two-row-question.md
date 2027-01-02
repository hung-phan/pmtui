---
id: TASK-85
title: 2026-12-09 — The authority floor was reading one row of a two-row question
status: Done
assignee: []
created_date: '2027-01-02T11:02:23Z'
labels:
  - journal
dependencies: []
ordinal: 85000
workflow_history:
  - at: '2027-01-02T11:02:24Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `PaneDialog` carries `wrapped_from`, every row the question continues from, and
`authority_text()` joins them to the question. All FOUR hard-floor call sites now ask about that:
`job_engine/drive.rs`, `stops.rs`'s `dashboard_answerable_dialog`, and both gates in
`dialog_advice.rs`. `docs/SPEC.md` gains the rule under "Terminal Menus"; `docs/decisions.md`
records why the backlog row's three `-J` options were withdrawn.

**Why** — tmux reports a wrapped question as two rows and the CONTINUATION row is the one ending in
`?`, so the scan anchors there and `question` is the fragment. `Shall I publish the change to the /
upstream mirror now?` carried no marker in `question`, so with `AutoFlow` and a `DelegableChoice`
the decider answered a publish prompt instead of escalating it. `docs/SPEC.md` puts publishing
without a person out of scope, so this was a stated guarantee the product did not keep.

**Evidence** — six tests: three that assert the floor's input (a two-row wrap, a three-row wrap,
and the gate itself through `dashboard_answerable_dialog`) and three that assert an absence (prose
above a dialog, each declining rule with a real row above, and the walk's cap). Red-on-revert
proven: with `authority_text()` returning `question` alone, those three fail and 1345 pass; the
absence tests pass either way, correctly. `cargo test --lib` is 1349 passed / 3 ignored with the
fix in.

**THE FIRST CUT OF THIS FIX WAS WRONG TWICE, and an independent review caught both before it
shipped** — it read ONE row above, which closed the hole at two rows and left it open at three, and
at 40 columns it returned `production` from the one row it read, so the gate looked closed while it
was passing on word placement. It also swept in any nearest non-empty row, so an agent's own
`I reset the worktree before measuring.` closed the gate on a harmless menu. Both are now tests. My
own first fixture was wrong for a third reason the test caught: `production` is itself a floor
marker, so the fragment already tripped the floor and the test would have passed for the wrong
reason.

**NOT run** — nothing drove a real wrapped dialog through a live narrow pane; the fixtures are the
shape tmux emits and the gate is pure. Nobody measured whether a pane narrow enough to force three
rows actually occurs in this deployment, so the three-row case is proven in code and not in the
field.

**Follow-ups** — two residuals, in `docs/review-backlog.md`. The decider is still handed the
fragment, which is a SAFETY residual: a dangerous act whose verb is not in `HARD_FLOOR_MARKERS`
reaches the model with its subject removed. And `question` is still the fragment for a human-facing
stop and the preview, against `docs/SPEC.md`'s Answer-surface rule. A second flaky
`remote::tests::fleet` test turned up while measuring; both are on the same row.
<!-- SECTION:FINAL_SUMMARY:END -->
