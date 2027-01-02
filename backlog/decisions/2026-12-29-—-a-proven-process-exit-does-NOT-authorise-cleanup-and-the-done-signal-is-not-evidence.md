---
id: decision-278
title: >-
  2026-12-29 — a proven process exit does NOT authorise cleanup, and the done
  signal is not evidence
date: '2027-01-02T10:59:21Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** the attestation guard on cleanup STAYS. A job's own completion signal does not authorise
retiring its row, pruning its checkout or purging its state. Only `Attested::ThisLaunchIsGone` does.

**Evidence:** a scheduled job's row never leaves on a machine with nothing else on the agent server.
Measured on a second machine at `d96af24`: two jobs at the same moment, same task, separate
registries and private sockets, one variable. Alone, `done` at 09:34:18 and the row survived 240
seconds of one-second polling; with one extra `sleep 900` session on that server, the row retired
inside the same poll. A spawned child has its PARENT'S terminal on that server, so the server
outlives it and answers. A scheduled task has no parent.

I proposed narrowing the guard: let a proven process exit authorise RETIREMENT while attestation
stays required to KILL. `pmtui-codex` refuted all three of its premises from the source.

- **"`job.done` proves the process exited, so no pane can be live."** The exact coexistence was
  already measured: a genuine foreground exit 0, a clean checkout, `remain-on-exit`, a SECOND CLIENT
  STILL ATTACHED, and the original socket moved and silent. The relocated server still reported that
  client. No forged byte and no live engine were needed. → "a socket path is an address, not a
  server process"; `docs/SPEC.md` already forbids retirement while a human is attached.
- **"Nothing can write to the checkout after the signal."** `wrapper_script`'s last act is the
  atomic `mv` after the foreground command, with no later git or hook step — but it does NOT wait
  for detached helpers that have closed the pipeline fds, and clean AT INSPECTION says nothing about
  a future write. A pane that is only being READ is protected too.
- **"The signal is trustworthy."** The file is job-WRITABLE and not writer-authenticated, so a
  syntactically valid `0` can predate the command's exit, and `job_wrapper_finished` accepts
  `Pending` and `Corrupt` as well as `Code`. The bound already accepted for that proof is a
  premature OUTCOME only, which is reversible; `retire` really prunes and purges.

**Alternative rejected:** widening `may_prune`, and the narrow "retirement only" rule above. Both
rest on the done signal being evidence of a quiet machine. It is evidence of one process's exit,
which is a different claim.

**Consequence:** the scheduler must make the attestation ANSWERABLE rather than weaken it. The
first branch to test is a scheduler-owned tmux server kept observable with `exit-empty off` before
the last job can exit: `tests/integration/driver.rs` already proves an empty LIVE server answers with
its identity and `present: false`, which is `ThisLaunchIsGone`. That is a SERVER-WIDE option, so its
ownership and lifetime must be scoped explicitly and a shared human server must not be changed
silently. Failing that scope, attest that the original server PROCESS ended; a socket error alone
cannot say so. Any fix here is re-measured by the alone/keeper pair PLUS an attached moved-socket
negative control, which must retain the row, the log, the checkout and the client.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

