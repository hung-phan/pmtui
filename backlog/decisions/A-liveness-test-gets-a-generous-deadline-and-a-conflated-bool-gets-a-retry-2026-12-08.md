---
id: decision-85
title: >-
  A liveness test gets a generous deadline, and a conflated bool gets a retry
  (2026-12-08)
date: '2027-01-02T10:55:33Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `a_spawned_poll_fills_its_hosts_snapshot` waits 30s for the poll thread, not 2s,
  and `an_ack_reports_only_what_the_far_side_confirmed` retries its POSITIVE leg five times. Both
  are in `src/remote/tests/fleet.rs`; neither weakens what is asserted.
- **Why** — two DIFFERENT flakes, both found the hard way. The `tests` job went red on the v0.3.9
  release commit while the identical tree passed on its own branch minutes earlier, which is what
  proved it was neither the bump nor the code.
  - The poll test has to get a thread scheduled, forked, exec'd and read inside 2s. A CI box
    running the whole suite under coverage beside real tmux can lose that race on working code. A
    deadline that is too long costs only the time a GENUINELY broken poll takes to be reported; one
    that is too short costs a red build on working code, which is dearer — it teaches the reader to
    re-run rather than to read.
  - `ack_outbox` is `output().is_ok_and(|o| o.status.success())`. That conflation is RIGHT for the
    caller, which re-offers either way, and wrong for a test: `false` carries both "the far side
    refused" and "the spawn failed here", and the far side in this test is a shell script that
    cannot refuse. The negative leg needs no retry, because a nonzero exit is not transient.
- **Rejected** — `ETXTBSY`. It was my first theory, it fits the shape, and it has NO evidence: 25
  local loops of the whole module at 16 threads produced zero failures, and the only spawn errors
  were the expected `NotFound` from the deliberately-missing-binary tests. Recorded so the next
  reader does not re-derive it.
- **Rejected** — re-running until green. The first re-run was REFUSED ("this workflow is already
  running") while another job was in flight, which is worth knowing: a re-run during a live run is
  a no-op, so "I re-ran it" must be checked rather than assumed.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

