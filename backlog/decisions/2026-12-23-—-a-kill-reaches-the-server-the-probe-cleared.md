---
id: decision-251
title: 2026-12-23 — a kill reaches the server the probe cleared
date: '2027-01-02T10:58:47Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `Driver` gains `terminate_bound` and `request_stop_bound`, which carry the attested
`<pid>:<start_time>` into the mutation instead of reconnecting by path. ONE `tmux if-shell -F`
connection tests both fields and holds the mutation in its TRUE branch. `session_ops::remove` (via
`Reach::EndIt { bound }`) and the harvest's cancel are the two callers that bind; `expected: None`
keeps today's unbound call, so a chat child — which records no incarnation by design — is untouched.

**Evidence.** Measured on 3.6a, and `pmtui-codex` measured the same three outcomes independently:
a wrong `start_time` prints the mismatch marker at **rc 0** with the target still ALIVE; the correct
pair against an absent target exits 1 with the bound marker and `can't find session: <name>`; the
correct pair against a present target exits 0 with both markers and the session is gone, last session
on the server or not. So REQUIRING rc 0 AND A POSITIVE MARKER is the guard, and the exit code alone is
not. A fourth case: a socket nothing listens on prints no marker either way (`error connecting to`),
so silence can never be read as an absence.

**BOTH BRANCHES PRINT A MARKER, so nothing is classified by a marker's ABSENCE.** The false branch
prints `pmmismatch` and the true branch prints `pmbound` BEFORE the mutation, which makes the identity
claim positive in both directions. That also removes every stderr wording from the decision — measured
here with `exit-empty off`, a live-but-EMPTY server with a MATCHING identity answers the bound kill
with `pmbound` and `no current target`, a wording that names no session and matches no absence
predicate. Reading the markers keeps "a live but empty server is not a failed kill" on the bound path
and adds the identity check that arm did not have.

**What it does NOT do.** It binds the server INCARNATION only. A same-named session RECREATED on that
same server is not distinguished, and nothing here proves the expected server died. `terminate` itself
is unchanged, so `session_already_gone`'s four measured wordings and the idempotence contract — a
restart on a host whose tmux is not up must not fail — stand exactly as they were.

**The identity and the session name are VALIDATED, not quoted.** Both are interpolated into a string
TMUX parses: an unvalidated identity carrying `#{` would rewrite the test it is bound by, and a name
carrying `;` would re-split the branch and aim the kill elsewhere. `only_on_server` parses two `u64`s
(the same rule as `parse_server_identity`, and the `ID:1234:` reading is why) and `plain_name` accepts
only what `session_name` produces. A refusal costs a kept row; a mis-parse kills the wrong target.

**The signal binds too, and that is a reading rather than the signal.** `request_stop`'s pane-pid
lookup has the same shape — a replaced server hands out a STRANGER'S process group — so the bound form
only prints `#{pane_pid}` on the expected server. Nothing can bind a kernel signal to a tmux server;
what is bound is the read that CHOOSES the target. An empty reading still means "no pane", which is
the outcome a stop request wanted.

**Callers left alone, each for a reason.** `pause`, `restart` and `resume` kill the project terminal
to start it again and delete nothing on the strength of it. `fork_core::discard` and the `job_engine`
reaps have no probe to carry an identity from — `job_engine` would need `StepHandle.server` threaded
through `JobRun`, and "a consult's reap is cleanup, not evidence" already set that policy.
`daemon::reap` sweeps by NAME and has no per-row identity at all.

**Mutation run.** Unbinding the two callers fails
`remove_refuses_when_the_server_changed_between_the_probe_and_the_kill` and
`a_cancel_signals_and_kills_only_the_server_its_probe_cleared`. Trusting rc 0 fails
`rc_zero_without_the_marker_is_not_a_kill` and the real-tmux
`terminate_bound_kills_only_the_server_it_identified`. Dropping the `start_time` half fails both the
condition test and the real-tmux one, whose stranger identity differs in that field alone. Dropping
the two validations fails `an_identity_that_is_not_two_numbers_builds_no_condition` and
`only_a_plain_session_name_may_be_embedded_in_a_branch`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

