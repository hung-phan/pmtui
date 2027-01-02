---
id: decision-314
title: 2026-12-31 — a pane's PATH is its shell's, not the server's
date: '2027-01-02T11:00:08Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen.** Every acceptance fixture that writes a stub engine onto `PATH` also sets
`SHELL=/bin/sh` on the process that creates the tmux server — the two `tmux` wrappers in
`tests/integration/stubs.rs`, and the `scheduler_server`, `session_fork`, `session_restart` and
`job_scheduler` fixtures.

WHICH FIXTURES NEED IT is decided by WHERE the stub is prepended, not by whether a stub exists. A
fixture that passes `PATH` to a process which later LAUNCHES tmux (`.env("PATH", …)`) needs it: the
pane's shell rc runs afterwards and wins. A fixture whose pane COMMAND is the string
`PATH='<stub>':"$PATH" exec pmtui …` does not: that assignment is evaluated by the pane's own shell,
after its rc, so the stub is already in front. `create_form`, `direct_dispatch` and
`pmtui_fixture` are the second kind and were never affected. `pmd doctor` launches no pane at all. The suite then needs no special invocation. `AGENTS.md` records the trap beside the
decider's `PATH=` line, because the two look alike and the decider's answer does not work on this
one.

**Evidence.** `src/tmux/real.rs` documents that "a pane inherits the tmux SERVER's global
environment … which is exactly how the acceptance tests put a stub engine in front of a pane". The
server half is true and the conclusion is not. Probed directly on the devbox: with the stub
directory first on the launching process's `PATH`, `show-environment -g PATH` reported
`PATH=/tmp/pathprobe2/bin:/usr/bin:/bin` — the stub's — and a pane on that same server resolved
`/home/phahng/.toolbox/bin/claude`. Printing the pane's own `PATH` showed six directories prepended
ahead of the stub. `tmux -f /dev/null` changed nothing, which rules out `~/.tmux.conf` and its
`default-command "$SHELL --login"`.

The cause is zsh, not tmux: tmux runs a pane command through `$SHELL -c`, and zsh sources
`~/.zshenv` on EVERY invocation, non-interactive and non-login included. `/bin/sh` is bash-as-sh,
which with `BASH_ENV` unset sources nothing — so `SHELL=/bin/sh` leaves the pane's `PATH` exactly
the server's, and the stub wins.

**Cost of not knowing.** `a_due_task_runs_with_no_dashboard_because_pmd_starts_a_draining_broker`
ran a REAL Claude against the fixture's task "sweep the logs", which a careful agent answers
`NeedsHuman` — it does not say which logs, or whether "sweep" means delete, rotate or scan. The
assertion is `receipt.state == Done`, so the test failed after 60s with an opaque receipt dump, and
a DIFFERENT set of tests failed on each run because the verdict was a live model's. Two full local
runs and one wrong root cause (`~/.tmux.conf`) were spent before the pane's `PATH` was printed.

**Alternative rejected: documenting `SHELL=/bin/sh` as the invocation.** It was measured working —
the five `scheduler_server` tests went from a 60s failure to passing in 24s — but it cannot reach
`session_fork` or `session_restart`, whose fixtures call `.env_clear()` and so drop any outer
`SHELL`; tmux then falls back to the passwd shell. A gate whose correctness depends on remembering
an environment variable is also one that silently lies to whoever forgets. Setting it inside each
fixture fixed both of those in 1.26s with no variable at all.

**Also rejected: weakening the assertion.** Asserting the receipt's summary is the stub's `SUMMARY`
would have turned the failure into a clear message, but it would also have left the mandatory local
gate permanently red, and a gate that cannot pass stops being run.

**Consequence.** Any future acceptance test that shadows a binary by prepending to `PATH` is subject
to this. The stub is only in front of a pane when the pane's shell does not rewrite `PATH` — assert
on something the stub alone produces if that matters, rather than assuming the shadow took.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

