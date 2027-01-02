---
id: decision-256
title: 2026-12-23 — a bound kill still has to name its absence
date: '2027-01-02T10:58:53Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `classify_bound_kill` returns `AlreadyGone` only for the two stderr wordings that mean
"not on the server that answered" — `can't find session` naming the session, or `no current target`
from a server holding none. Every other reply after the `BOUND` marker is `Unconfirmed`.

**Evidence.** `pmtui-codex` reviewed the first version and found it read EVERY non-`KILLED` outcome
after `BOUND` as absence. `BOUND` proves WHO ANSWERED; it does not prove the session was gone. A
sequence that stopped for any other reason would therefore have become `AlreadyGone`, which
satisfies `kill_is_settled`, which lets `drop_row` publish `cancelled` and delete files — on the
strength of an ambiguous reply.

**Why this is the same rule the unbound path already had.** `Driver::terminate` has required
`stderr.contains("can't find session") && stderr.contains(session)` since the measurement recorded
under "a live but empty server is not a failed kill" (`real.rs:1049`), for a reason the comment
there states: tmux puts the socket PATHNAME into its diagnostics, so a bare substring lets a
pathname decide whether files get deleted. Binding the kill was supposed to ADD evidence. It must
not license a weaker reading of that evidence than the path it replaces.

**MATCHED AS WHOLE LINES, AND ONLY ON FAILURE.** `pmtui-codex` re-reviewed the substring version
against upstream 3.6a `cmd-find.c` (977-984, 889-915, 819-835) and measured both wordings on a
private server. Two holes: a target named `pm-live` accepted an absence reported for `pm-live-old`,
because the name was matched as a SUBSTRING and one name is a prefix of the other; and any text
merely mentioning `no current target` counted, including in a SUCCESS response that never printed
`KILLED`. Both accepted strings are FAILURE diagnostics, so the status must be unsuccessful and the
diagnostic must be the whole line. The earlier wrong-name control could not catch the first, because
its two names did not overlap.

**And attribution is what the bound path ADDS, not a wider notion of absence.** The first version of
this rule required `can't find session` and the name, full stop, and a real-tmux test caught it:
`a_live_but_empty_server_is_not_a_failed_kill` asserts the bound path keeps the same arm, and a live
server holding no sessions answers `no current target`, which names nothing. The bound path may
accept that wording precisely because `BOUND` already proved WHOSE server said it, where the unbound
path has to ask a listing to find out. The unit suite now pins that case too
(`an_empty_expected_server_is_this_launchs_absence`), so it does not depend on having tmux.

**Rejected.** Treating rc 1 after `BOUND` as absence because that is what the measured absence cases
produce. It is also what every other failure produces, and the classifier cannot tell them apart
without a wording that says the target is not there.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

