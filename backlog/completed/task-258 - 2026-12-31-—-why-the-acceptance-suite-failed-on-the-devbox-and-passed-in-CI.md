---
id: TASK-258
title: 2026-12-31 — why the acceptance suite failed on the devbox and passed in CI
status: Done
assignee: []
created_date: '2027-01-02T11:05:18Z'
labels:
  - journal
dependencies: []
ordinal: 258000
workflow_history:
  - at: '2027-01-02T11:05:19Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Two full local runs of the ignored suite failed on `scheduler_server` while CI's `real-tmux` passed
on the same commit. The cause is not the code and not load: tmux runs a pane's command through
`$SHELL -c`, zsh sources `~/.zshenv` on every invocation, and this machine's `~/.zshenv` prepends
six directories to `PATH` — so the real `claude` sat in front of the fixture's stub, and a live
model's verdict on the fixture task decided the assertion.

Every fixture that writes a stub engine now sets `SHELL=/bin/sh` on the process that creates the
tmux server, so the suite needs no special invocation. `scheduler_server` went from a 60s failure to
passing in 24s; `session_fork` and `session_restart`, which `.env_clear()` and so could not be
reached by an outer variable at all, went from timing out to passing in 1.26s. `AGENTS.md` records
the trap beside the decider's `PATH=` line, because the two look alike and that answer does not work
on this one.

The first wrong hypothesis was `~/.tmux.conf`'s `default-command "$SHELL --login"`. `tmux -f
/dev/null` disproved it: the config file is not what loads `~/.zshenv`. Printing the pane's own
`PATH` is what answered the question, and should have been the first step.

→ `docs/decisions.md`, "a pane's PATH is its shell's, not the server's".
<!-- SECTION:FINAL_SUMMARY:END -->
