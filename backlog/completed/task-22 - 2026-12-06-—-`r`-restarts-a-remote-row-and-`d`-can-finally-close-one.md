---
id: TASK-22
title: 2026-12-06 — `r` restarts a remote row, and `d` can finally close one
status: Done
assignee: []
created_date: '2027-01-02T11:01:20Z'
labels:
  - journal
dependencies: []
ordinal: 22000
workflow_history:
  - at: '2027-01-02T11:01:21Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the human chose "implement r and f first" over merging, so `r` is done.

- `pmtui session --restart`, and the dashboard's `r` delegates to it. `session_ops::restart` is the
  one implementation for both; `src/bin/pmtui/launch.rs` holds the launch it needs
  (`start_undriven`, `seed_conversation_id`, `effective_conversation_id`), extracted from `App` so
  a CLI runs exactly what the dashboard runs.
- `ConfirmTarget` resolves a confirmation's row for either machine. That fixed a live bug: `d` on
  a remote row said "gone from the list" and never opened its confirm, so a remote session could
  not be closed at all.
- `r` is out of the refusal lists in `AGENTS.md` and `docs/SPEC.md`.

**Why** — `r` and `f` were the last two verbs that refused on a remote row. The recorded obstacle
(too many injected dependencies) was wrong: the launch needs four values, all of which a CLI has.

**Evidence** — `tests/integration/session_restart.rs` against real tmux: two restarts through the
real CLI, the pane's pid changes, both launches carry the same conversation id, and the test fails
when the relaunch is skipped. Three unit tests on the core (undriven relaunch, driven row wakes pmd
instead, a job row refuses terminally) and two remote-gate tests (`r` confirms then delegates; `d`
reaches its confirm). Full suite green: lib 1245, bin 1309, clippy clean.

Also recorded: I added a `wait_pane_gone` guard on a theory about `kill-session` being
asynchronous, then traced it and found the pane already gone — the real cause was my test
restarting before the first engine wrote its argv. The guard went; the trace is in
`docs/decisions.md`.

**Follow-ups** — `f` (fork) still refuses: it needs the spawn broker on the far side, which is a
different shape from a lifecycle verb. `v` (the decision log) stays refusing by design.

---
<!-- SECTION:FINAL_SUMMARY:END -->
