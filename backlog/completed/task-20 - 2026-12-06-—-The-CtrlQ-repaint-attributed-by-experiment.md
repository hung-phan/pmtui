---
id: TASK-20
title: 2026-12-06 — The Ctrl+Q repaint, attributed by experiment
status: Done
assignee: []
created_date: '2027-01-02T11:01:18Z'
labels:
  - journal
dependencies: []
ordinal: 20000
workflow_history:
  - at: '2027-01-02T11:01:19Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `tests/integration/terminal_handoff.rs` (new, ignored like every real-terminal
acceptance test): a real pmtui in a real tmux pane hands the terminal to a stub `$EDITOR` that
clears the screen, prints a marker and leaves three modes set, and the frame that follows must
carry none of it and must be the dashboard's own.

**Why** — the multiplexing and the post-handoff repaint shipped in one commit, so the clean Ctrl+Q
frame I observed could not be credited to either. The reviewer proposed a specific alternative: an
ssh `ControlPersist` master forked into pmtui's process group without `setsid`.

**Evidence** — the alternative is refuted by measurement. A master established by an `ssh -t`
client on a real tty (`/dev/ttys003`, pgid 2306) persists as `pid 2481, ppid 1, pgid 2481,
tty ??` — own session, reparented to init, controlling terminal released. And the surviving
explanation is confirmed by removing it: with `RESET_INHERITED_MODES` and both clears taken out,
the new test fails because the dashboard's own chrome is absent from the frame after the child,
leaving the screen as the child left it. Restored from git, it passes again. `$EDITOR` was chosen
as the handoff because it needs no engine, no network and no re-exec, so only the repaint is under
test.

**Follow-ups** — `r` (restart) and `f` (fork) still refuse on a remote row. The coverage gate
cannot be run through `tests/coverage_test.sh` under a backgrounded shell here: `LLVM_COV`/
`LLVM_PROFDATA` do not reach `cargo llvm-cov` that way, so it must be run in the foreground
(no rustup on this machine, hence no `llvm-tools-preview`).

---
<!-- SECTION:FINAL_SUMMARY:END -->
