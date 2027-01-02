---
id: decision-318
title: 2026-12-31 — already paused is not a far write
date: '2027-01-02T11:00:14Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen.** `pause_session` answers a PAUSED REMOTE row before the remote arm:
`"<name> is already paused — Enter resumes it"`, and nothing crosses the network. Remote only — a
local paused row keeps going through `refuse_unstartable` first.

**Evidence.** `p` on a paused far row sent a second `--pause` over ssh. The stub's own argv proved
it: `'session' '--id' 'alpha' ... '--pause'` on a row whose listing said `enabled:false`. The
already-paused refusal reads the LOCAL REGISTRY (`reg.projects.iter().find`), and a remote row is
not in it, so the far row skipped the refusal entirely and was told "done over there" instead of
which key lifts the pause.

This is the one local-looking gate that belongs ABOVE the remote arm, against the usual rule in
`docs/DESIGN.md`. The reason the rule exists is that a gate reading the local registry would refuse
a remote row for not being there; this one reads the VIEW, which carries `enabled` for both kinds.

**Why remote only.** Gating on `!enabled` alone was tried and REVERTED: it preempted
`refuse_unstartable`, so an incomplete fork row and a staged spawn row lost their specific refusals
and were told "already paused" instead. Two tests failed and were right to. A far row has no local
entry, so there is nothing more specific to say about it.

**Found by settling a test's name.** `p_on_a_paused_remote_row_resumes_it_too` asserted only that
SOMETHING reached the host, which a `--resume` mutation survived — the doubt recorded on the
backlog. Asserting which verb crossed is what exposed the defect. The test is now
`p_on_a_paused_remote_row_is_refused_here_rather_than_paused_again` and asserts
`nothing_in_flight`, because a wording assertion about absence rots.

**Alternative rejected.** Making `p` resume a paused row on the dashboard, mirroring the Board
projection's arm. `pause_refuses_what_it_cannot_pause` pins the opposite deliberately: the
dashboard's `p` EXPLAINS rather than acts, "a key that looks broken" being the recurring complaint
this UI is written against. Changing it broke that test and
`a_started_spawn_row_is_not_staged`, which caught `p` starting a row that was deliberately not
started. The two projections differ by design, and this change does not touch that.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

