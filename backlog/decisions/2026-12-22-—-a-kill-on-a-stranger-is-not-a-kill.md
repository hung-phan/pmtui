---
id: decision-225
title: 2026-12-22 — a kill on a stranger is not a kill
date: '2027-01-02T10:58:14Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `reach_for_removal` no longer treats a matching socket NAME as proof that the terminal
it is about to kill belongs to the row. In the `Endpoint::At(_)` arm, a row whose launch recorded a
server identity is checked against `observe_server` through `attest`: `StillRunning` and
`ThisLaunchIsGone` proceed, and `AnotherServer`, `Unverifiable` and `NobodyAnswered` refuse. `attest`
and `Attested` widen from `pub(super)` to `pub(crate)` so ONE function decides what an identity match
means; the comparison is not reimplemented here.

**A ROW THAT CANNOT BE VERIFIED STAYS UNREMOVABLE THROUGH ORDINARY `remove`, AND THAT IS THE SHIPPED
ANSWER.** Asked directly whether this strands such a row for ever, `pmtui-codex` answered yes, say so
explicitly, and ship the refusal: retain the row, the checkout, the branch, the runtime state and the
parent receipt, and NAME what was kept and its paths. Two alternatives were offered and BOTH REJECTED
— an address-only fallback for rows with no identity, and a human "remove anyway" confirmation — on
one ground: neither supplies the missing identity, and while an operator may consent for their own
row, the NAME may identify someone ELSE'S live terminal. The refusal does not advise a relaunch and
never backfills identity from whoever occupies the address now.

AND THE FORGET VERB IS NOT A PREREQUISITE. The backlog row this closes said refusing an operator's
explicit removal "needs a verb that forgets a row while keeping its artifacts, which does not exist",
and that was the reason the behaviour stood. `pmtui-codex` answered it directly: ship the refusal
without it. The forget spec stays refused → "a forget verb was specified three times and is still not
buildable"; what replaces it here is a refusal that NAMES the kept paths, so a person can act on the
artifacts by hand.

**Evidence.** `pmtui-codex` reproduced the loss this closes: against a STABLE replacement server with
no same-named pane, the kill answers `AlreadyGone`, `kill_is_settled` is satisfied, and the removal
takes a live job's checkout and row. No kill succeeded and there was no probe-to-kill race, so "a
kill nobody answered is not a kill" could not reach it — that fix rules out SILENCE and this one rules
out SUBSTITUTION.

Three mutations, three distinct tests. Dropping the identity check fails
`remove_refuses_when_another_server_answers_the_launchs_socket` and
`remove_refuses_when_the_answering_server_will_not_identify_itself`. Refusing `StillRunning` too fails
`remove_proceeds_when_the_launchs_own_server_answers`. Applying the guard to a row that records no
identity fails `remove_leaves_a_chat_child_that_records_no_server_on_its_old_path`.

**THE SCOPE IS `launch.server`, AND IT NEEDED NO NEW CONCEPT.** `pmtui-codex` warned that an
unconditional "a launched row with no identity is unverifiable, therefore refuse" rule would strand
every NEW chat child and not merely a legacy job, because broker-launched chat children deliberately
record none. Recording identity at `launch_interactive` is the other way out and it was already
designed, reviewed and REFUSED → "a chat child records no server incarnation, and that is correct".
Reading the code settled it: `spawn_step` records the launch's own reported identity and
`launch_interactive` reports `None`, so `launch.server` IS the boundary. That also puts the guard
where the cost is, since the automatic harvest — the only place a machine deletes a checkout with
nobody asking — handles jobs only.

**The scoping test passed for the wrong reason first, and mutation is what found it.** It used the
shared `fixture()` row, which has no `launch` at all and therefore takes `Endpoint::Unknown` without
ever reaching the guarded arm — so it stayed green when the guard was deliberately widened to every
launched row. It now builds a real chat child: `kind: Chat`, `socket: Some`, `server: None`. A test
for a scope must enter the scope.

**What this does NOT fix.** The probe-then-kill race is untouched and stays its own row: the kill is a
SECOND connection, so the server verified here can still be replaced before `kill-session` lands. The
distinction `pmtui-codex` measured for closing that — `if-shell -F` on `pid` and `start_time` in ONE
connection, requiring rc 0 AND a `KILLED` marker, because a wrong `start_time` also returns rc 0 with
the target alive — is recorded on the `terminate, request_stop` row in `docs/review-backlog.md` and
reproduced on this devbox. Nothing here binds the mutation to the connection.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

