---
id: TASK-42
title: 2026-12-07 — Resuming a paused session starts its agent on either machine
status: Done
assignee: []
created_date: '2027-01-02T11:01:40Z'
labels:
  - journal
dependencies: []
ordinal: 42000
workflow_history:
  - at: '2027-01-02T11:01:41Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `session_ops::resume` is now the one implementation, shared by the dashboard's
`Enter` on a paused row and `pmtui session --resume`; `App::resume_session` is folded onto it.

**Why** — the human reported that resuming a paused REMOTE session showed nothing and turned the
status red, and that only walking to the host and pressing Enter there fixed it. `pause` kills the
agent, so re-enabling the row alone leaves a session with nothing running. The local path always
started the agent — its own comment records that earlier fix — while the delegated verb was
`set_enabled(true)` and nothing else. On Standard nothing would ever start it.

**It is the pause lesson, unlearned on the other side.** AGENTS already says a delegated pause
writes both switches and ends the agent, because writing only `registry.enabled` once reported
"paused" over a far agent still running. Pause got a shared implementation then; resume kept two
copies, and they drifted. Folding the dashboard's copy on is the actual fix — patching only the CLI
would have left the trap for the next change.

**Evidence** — three tests mirroring pause's own, each failing when resume is reverted to the
switch alone; 1374 pass. A driven row wakes pmd rather than launching behind its back, and with no
pmd to wake the outcome refuses instead of reporting done, which was the dishonest half of the bug.

**Review found six defects and all six are fixed.** Two were introduced by the fold itself, and
the gate for both lived in the CALLER rather than the helper I was diffing against:
`ensure_daemon` ran unconditionally, and it SPAWNS a detached pmd — so resuming a Standard row
started the supervisor for every other enabled project, against a rule `restart_agent` obeys three
lines away and that was already pinned for `r`. And `pmd_ready` came from the daemon lease, which
answers "no pmd" about one this dashboard just spawned (`spawn` returns before the child flocks),
so the status told a human to start what had just started. `DaemonEnsure::is_up()` exists for
exactly that and `restart_agent` already used it.

The rest: the live-pane guard overloaded `started: None`, so a Standard row with a surviving pane
reported "resumed on Autopilot" — `Resumed::already_running` is the third state that cost; a stale
doc block was left stacked above the new one, and it was the written guard rail for the first
defect; and two of my own claims were wrong. I said the warning arm was "pinned separately" — review
disproved it by replacing three status arms with `unreachable!()` and watching all 1371 tests pass,
since `Resumed::outcome` is a different function that touches neither the wording nor the
first-Message clearing. The formatter is extracted now and all seven arms are walked. And my comment
on the live-pane guard named the wrong harm: real tmux's launch is idempotent, so nothing
double-starts; the damage is `seed_conversation_id` writing a freshly minted uuid into
`registry.json` for a live session, which the next restart then resumes on.

**Real-tmux suite** — 60 passed, 13 failed on this laptop, against 59/14 on `main`. The
pause/resume acceptance test (`p_pauses_a_session_and_m_starts_it_again`) PASSES. The 13 are the
known environmental set, and the one that was new to this run
(`autopilot_dial::r_restart_standard_codex_resumes_the_exact_live_user_rollout`) fails identically
on clean `main` — checked by stashing. The failing set shuffles between runs here, which is itself
a signal about this machine rather than the tree.

**CI's function gate caught two holes a green local suite could not.** `tests` failed on
`session_cli.rs` (functions 93.5%) and `session_ops.rs` (94.7%) while every line was covered. The
two culprits were closures: resume's `map_err` on `start_driving_now` — the "resumed, but could not
wake pmd" arm, now covered by making `control.json`'s own directory read-only (its parent, because
`write_atomic` does `create_dir_all` and would recreate a merely-missing path) — and the
`PMTUI_BIN`/`current_exe` fallback, which I had COPIED into the resume arm from the restart arm.
That duplicate is now one `managed_pmtui_bin`, and its last tail went from `unwrap_or_else` to
`unwrap_or`: the closure is only reachable when `current_exe` fails, which no test can arrange, so
it was an untestable function the gate counted. Measured with `LLVM_COV`/`LLVM_PROFDATA` pointed at
Homebrew LLVM, reading zero-hit function records rather than the percentages — which is the one
thing the local mismatch does not spoil, since a function with no executions is zero under any LLVM.

**Follow-ups** — nothing outstanding on resume. Cross-host messaging is parked on its own branch
with the send leg built and the pulled-reply mechanism designed but not implemented.
<!-- SECTION:FINAL_SUMMARY:END -->
