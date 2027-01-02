---
id: decision-264
title: 2026-12-24 — a killed test run cannot clean up after itself
date: '2027-01-02T10:59:03Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
The integration fixture tears down its two tmux servers in `Drop`. `Drop` does not run when the
test process is KILLED, so a cancelled or SIGKILLed run abandons its servers — and everything
their panes started keeps running.

**Measured, twice in one day on the devbox.** The first time: one `pmtui` plus an orphaned `claude`
REPL alive 7h22m from dead run 1484834. The second, while looking for something else entirely: five
abandoned servers and a `claude` REPL alive **21 hours**, started Dec 23 09:33 under fixture dir
`/tmp/.tmpwcYCTL`. Four owning runs (3744493, 3603649, 1571221, 2940286) were all dead. So this is
a recurring class and not an incident — a day of a REPL's tokens, per abandoned run.

**The sweep runs at START, not at exit.** No exit path can be made to run on SIGKILL, so the only
place a fix can live is the next run's startup. `pmtui_fixture.rs` sweeps once per test process,
before it names its own sockets.

**The pid in the socket name is the identity.** The fixture already names sockets
`am-<tag>-<pid>`, so "is the run that owns this still alive?" is answerable with `kill -0` rather
than guessed from an age or a session count. THE DIRECTION OF THE ERROR IS CHOSEN: a REUSED pid
reads as alive and its socket is spared, which leaks one more run. Killing a server that is still
somebody's would take down a live test, and a developer running two suites at once is ordinary.
Both directions are tested — `the_sweep_spares_a_server_whose_owning_run_is_alive` is the half that
matters.

Scope is `am-*` only, the sockets this fixture owns. Ad-hoc sockets without a pid in the name
(`pmdog`, `pm-race`, `probe-a`) are left alone: there is nothing in them to prove an owner with.

**Rejected — a lifetime cap on the fixture's tmux server.** It bounds the leak instead of ending
it, needs a timeout long enough for the slowest test (the real-tmux leg runs ~780s), and a cap that
fires mid-test fails a healthy run. A sweep keyed on a provably dead owner has neither problem.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

