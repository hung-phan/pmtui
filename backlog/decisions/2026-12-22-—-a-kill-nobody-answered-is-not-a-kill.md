---
id: decision-224
title: 2026-12-22 — a kill nobody answered is not a kill
date: '2027-01-02T10:58:13Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `Driver::terminate` returns `Killed { Confirmed, AlreadyGone, Unconfirmed { detail } }`
instead of `Result<()>`. `Killed::kill_is_settled` tells a caller whether anything at that ADDRESS
settled the question of a kill — it is NOT authority to delete files, for the reason set out below,
and an earlier draft of this paragraph said it was. `session_ops::remove` refuses on `Err` and on
`!kill_is_settled`, with
a distinct message for each. The harvest's cancel path treats `Unconfirmed` as a kill failure, which
keeps the marker and retries rather than publishing `cancelled`.

**Evidence.** `pmtui-codex` REPRODUCED the loss against `aedc818` — that is, with "a kill that failed
stops the removal" already in place. With no replacement server, it moved a live child's private
socket PATHNAME and independently verified the pane. `session --remove --yes` returned 0,
`changed: true`, "proj: removed"; the original pane was still alive and the checkout and row were
gone. The connection error is normalized to a SUCCESS by `session_already_gone`, so it never reached
the `Err` guard.

Reproduced here as a mutation: removing just the `!kill_is_settled` arm leaves the earlier guard's own
test PASSING and fails `remove_refuses_when_no_server_answered_the_kill`. One guard does not cover the
other, which is exactly what the two tests now pin.

**The mapping is measured against real tmux, not against predicates a test feeds itself.** The unit
tests cover `session_already_gone` and `server_never_answered` with strings the test wrote, so they
cannot catch a branch that reads the wrong wording or runs in the wrong order.
`terminate_separates_a_kill_from_an_absence_from_a_silence` (`tests/integration/driver.rs`) drives all
three variants off real stderr on a private socket: a live session killed (`Confirmed`), the same name
again while a second session keeps the server up (`AlreadyGone`), and a socket no server ever listened
on (`Unconfirmed`). Each of the three branches was then mutated in turn and each failed exactly one
named assertion in that test, so none of them is carried by the others.

**What was wrong in the previous entry, said plainly.** "A kill that failed stops the removal"
deprioritised the split on the grounds that a terminate outcome can only ever be address-level and
never identity-level. That is TRUE about identity and was the wrong reason: the distinction a
destructive caller needed here is MUTATION EVIDENCE — was anything killed — which needs no identity
at all. `pmtui-codex`'s words: right about identity, wrong as a reason to retire the distinction.

**Idempotence is preserved, deliberately and narrowly.** `session_already_gone` keeps its exact
meaning as the union, so `restart` and `pause` are untouched and a restart on a host whose tmux is
not up still succeeds. `server_never_answered` carries only the silence half, and only `terminate`
reads it. The split is in what is REPORTED, not in what is tolerated.

**`kill_is_settled` IS NOT AUTHORITY TO DELETE FILES, and an earlier draft of this entry said it
was.** `pmtui-codex` reproduced the limit against the working tree: a stable replacement server with
no same-named pane answered `AlreadyGone`, while the original job and its viewer were still alive and
the receipt still `Ready` — and the removal took the checkout and the row. No kill succeeded and
there was no probe-to-kill race. The predicate rules out SILENCE. It cannot rule out SUBSTITUTION,
because `kill-session` cannot say which server answered. A destructive caller needs this AND an
identity it trusts.

That is not a reason to revert this fix, and not a reason to refuse `AlreadyGone` across the board
either. The ordinary already-stopped case is served WITHOUT A KILL: when an incarnation-aware
`observe_server` shows the launch's own recorded server with the target absent, a row can be retired.
A mismatched identity, a missing one, or an unreachable address cannot supply that authority.

**AND A SOCKET PATHNAME MUST NOT DECIDE THE CLASSIFICATION.** Also `pmtui-codex`: tmux puts the
user-selected socket PATHNAME into its connection diagnostics, so matching a bare substring of
arbitrary stderr lets the path choose the answer — a socket whose name contains an absence wording
would turn an unanswered address into a settled absence, undoing this distinction with no
substitution involved. Two defences: silence is classified FIRST, so a connection diagnostic cannot
reach the absence arm; and an absence must NAME THE TARGET, measured on 3.6a as
`can't find session: <name>`. An absence that cannot be attributed stays `Ok` for idempotence but
reports `Unconfirmed`, so unknown defaults to unconfirmed rather than to settled. No further absence
substrings: the same tmux answers a live-but-EMPTY server with `no current target`, and the
identity-aware listing is what settles that case. Pinned by
`a_socket_pathname_cannot_turn_silence_into_a_settled_absence`.

**Consequence a later change must respect.** This fixes SILENCE, not SUBSTITUTION. A kill that lands
on a replacement server at the same address is `Confirmed` and still wrong, because `kill-session`'s
stderr carries no `#{pid}`. `reach_for_removal` still compares socket NAMES. Those are two different
defects on `pmtui-codex`'s explicit instruction and they must stay two rows; one API may eventually
cover both, but a strict unconfirmed outcome does not close the substitution case and must not be
recorded as if it had.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

