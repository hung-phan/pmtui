---
id: decision-220
title: 2026-12-22 — a chat child records no server incarnation, and that is correct
date: '2027-01-02T10:58:08Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `launch_interactive` keeps returning a bare `LaunchOutcome`, and the chat arm of
`launch_child` keeps handing `promote` a literal `None` for the server
(`src/bin/pmtui/app/spawn_phases.rs:610`). A chat child records no incarnation. Nothing is built to
give it one.

**Evidence.** A design was written to close this as a gap and was refuted by an independent review
before any code. It claimed three consequences; two cannot happen, because **every reader of an
`Attested` verdict is gated on `LaunchKind::Job`**, and the gates are not near the readers:

- `src/bin/pmtui/app/spawn_harvest.rs:62-66` filters the candidate rows to `LaunchKind::Job`, which
  covers the `attest` at `:142` and — through the `cancel_asked` arm at `:99` —
  `stop_cancelled_job`'s at `:416`.
- `:219` refuses a receipt whose `kind != LaunchKind::Job` outright, which covers the orphan reader's
  `attest` at `:272`.

Those are the only three `attest` call sites in `src/`. So the `Unverifiable` reason string — "it was
launched before server identity was recorded" — is printed only for job rows, which already record
identities. The design asserted a person would read that false sentence about a chat child; no build,
past or present, can print it.

The third claim, that a chat row can never reach a prunable verdict, is true and is a **guarantee
rather than a defect**: `spawn_broker.rs`'s
`a_session_request_launches_an_interactive_child_that_is_never_retired` states it as the contract
("left alone by the retirement sweep forever, because its human closes it"), and `spawn_cli.rs:582`
refuses `--cancel` on a chat receipt for the same reason. The row's **kind** keeps it out of the
sweep, not the missing identity, so recording one changes nothing. Borrowing "silence is not death"
to argue a row must *become* prunable inverts that rule, which is about never acting on absence.

**Alternative rejected.** Capture the identity from the chat `new-session` the way `spawn_step`
already does (`-P -F "ID:#{pid}:#{start_time}"`), as consistency and as groundwork. Rejected because
it writes a field no reader consumes for that kind, for a verb that does not exist and whose
requirements are unknown — and it is not free: `LaunchOutcome` derives `Copy`
(`src/tmux/launch.rs:72`), the launch would move from `.status()` to `.output()`, the `ScriptedTmux`
stub would have to emit the format, and `interactive_launch_passes_each_managed_var_with_dash_e_before_the_command`
(`src/tmux/tests/real.rs:745-757`) asserts exact slice equality on everything after `-y <rows>`, so
inserting `-P -F` anywhere in that command breaks it.

**Consequence a later change must respect.** If the forget verb —
[`2026-12-22-forget-a-row-without-deleting-its-work.md`](superpowers/specs/2026-12-22-forget-a-row-without-deleting-its-work.md),
still unbuilt behind two open decisions — ever needs to attest a chat terminal, it needs the identity, and then **the identity may be taken
only from a `new-session` this process issued that reported success.** `AlreadyAlive` is the trap:
on that path our `new-session` never ran (`src/tmux/real.rs:589` and `:641`, the second after a
racing creator won), so recording whoever answers asserts ownership from a stranger's PRESENCE. That
is "a socket path is an address, not a server process" run backwards: that entry establishes that a
stranger's absence is not proof of absence; the mirror is that a stranger's presence is not proof of
ownership. Concretely, record a replacement server's identity on `AlreadyAlive` and its later absence
reads as `ThisLaunchIsGone` — prunable — while the original server still holds the pane with a viewer
attached. Note that `promote` is unreachable on `AlreadyAlive` (`spawn_phases.rs:618` routes it to
`finish_attempted`), so such a guard belongs at the driver, not the broker;
`tests/integration/driver.rs:735` is where the job path's equivalent is already pinned.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

