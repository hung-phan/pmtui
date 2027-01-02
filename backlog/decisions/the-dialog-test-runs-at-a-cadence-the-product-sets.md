---
id: decision-347
title: the dialog test runs at a cadence the product sets
date: '2027-01-02T11:00:53Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01.

**Chosen:** `supervisor_selects_a_live_multi_choice_end_to_end_over_real_tmux` seeds a 60-second
cadence, `CADENCE_MIN_S`, instead of 1 second. The product does not change.

**Evidence, from a trace of a failing run.** pmd sent the keys for options 2 and 3 and saved its
audit. One second later the cadence was due and it read the pane again. The dialog was half redrawn:
both boxes checked, no cursor. That frame classifies as human-only, so `park_dialog` wrote "waiting
on an interactive prompt in its own session" over the audit. With three copies of the test at once
on macOS, 4 of 9 runs passed at 1 second and 9 of 9 at 60 seconds.

**Why no product change.** After an answer pmd does not read the pane until the cadence is due. Every
product write of a cadence is clamped to 60 seconds or more, which is long after a dialog closes.

**The limit of that argument.** The clamp is on WRITE. The engine honours a shorter cadence that is
already on disk, such as a hand-edited file, and such a session can meet this race. `pmd doctor`
reports a human cadence outside the bounds. A clamp on read was not added: it would silently change
a value a person may have set on purpose.

**Rejected: hold dialog reads for 5 seconds after an answer.** It fixed the test too, and it guards a
state that no product write creates.

**Rejected: change the shared seed.** `the_next_nudge_echoes_the_agents_reported_next_step` waits for
a second nudge inside 60 seconds, and failed when it was tried.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

