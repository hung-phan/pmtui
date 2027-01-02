---
id: TASK-86
title: 2026-12-09 — `^X^E` works in a far session's goal composer
status: Done
assignee: []
created_date: '2027-01-02T11:02:24Z'
labels:
  - journal
dependencies: []
ordinal: 86000
workflow_history:
  - at: '2027-01-02T11:02:25Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `escalate_goal_edit` queues a `BriefEditTarget::RemoteSession` for a far row
instead of refusing; `finish_pending_brief_edit` reopens the goal field with the editor's text and
runs `submit_goal_edit`, which delegates. `Applies::LocalOverlay` and the key line's far-row
variant are removed, so the chip and `^X^E $EDITOR` are offered there. `docs/SPEC.md` (the goal
moved from "refuse" to "work" — stale since 2026-12-08), `docs/GUIDE.md` (also `Ctrl+E` corrected
to `Ctrl+X Ctrl+E`) and `AGENTS.md` updated.

**Why** — a human editing a devbox session's goal could not use `$EDITOR`.

**Evidence** — four tests in `src/bin/pmtui/tests/remote_gates.rs`, asserted on the argv the stub
ssh records: the chord is offered and aims at the far session; the edited text crosses as
`--goal`; an empty save sends nothing and arms nothing; after `m` the goal goes before the dial.
Red-on-revert, each separately: restoring the refusal in `prompts.rs` fails all four; restoring
the key line, and separately the chip gate, fails the first. The key-line assertion was VACUOUS in
its first draft (`^X^E` is also on the keybar chip) and now pins `^X^E $EDITOR`. Real binary under
tmux: a scratch dashboard whose host's `ssh_bin` was a stub running a SECOND scratch fleet
locally. `m` then `^X^E` on the far row ran `$EDITOR`, sent `--goal` (two lines) and then
`--tier autopilot`, and the far fleet's `brief.md` held the text; the local fleet had none.
`cargo test --locked` 0 failed. The devbox ran `tests/coverage_test.sh` on the first push and
it FAILED: `main.rs` fell to 94.77/95.24/94.80, because the new drain's editor-failure arm and its
plain empty-save arm had no test. Two more tests cover them.

**Follow-ups** — the same proof across a real ssh hop to the devbox needs a scratch session there,
which only a human can create.
<!-- SECTION:FINAL_SUMMARY:END -->
