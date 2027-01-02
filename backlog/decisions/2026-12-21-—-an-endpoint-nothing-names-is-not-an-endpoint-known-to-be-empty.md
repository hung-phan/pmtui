---
id: decision-210
title: 2026-12-21 — an endpoint nothing names is not an endpoint known to be empty
date: '2027-01-02T10:57:56Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — ONE provenance rule, resolved ONCE per row before anything is probed, signalled or
  written, and carried as `Endpoint` through the phase, the probe, the receipt and the attach argv.
  `Endpoint::Unknown` survives to the end: it is written as an EMPTY receipt field, never as this
  dashboard's own socket, and no destructive step acts on it.
- **Why this entry exists** — "the ROW records the endpoint, and a receipt about a row names it"
  (2026-12-21) fixed the probe and left four holes, each of which `pmtui-codex` then reproduced over
  two real tmux servers with isolated registries. Every one of them is a case where this dashboard
  answered for a child it could not see.
- **The receipt fallback needs IDENTITY, not just a request id** — a receipt is rewritten in place
  and a request id outlives the attempt that made it, so the id alone cannot say the socket inside
  belongs to THIS child. `receipt_is_about` also checks the session's id, root and tmux name, and
  the args hash where the receipt carries one. A field an older build left unset is not evidence
  against the receipt; a field that DISAGREES is.
- **Resolve FIRST, then ask only that server** — the previous shape asked our own server first and
  the recorded one only after, as a rate-limiting measure. That reads "alive on ANY server" as the
  criterion, and a tmux session is named from the row's id and root alone, so an unrelated namesake
  HERE masked a finished child on its own server for as long as the namesake lived. Measured: row
  valid and naming A, child finished on A, a same-named inert pane on B, and three seconds later the
  receipt was still `ready` with the row still enabled.
- **A cancel is DELIVERED at the endpoint, not left pending** — this reverses "an unreachable child
  is LEFT, not answered and not stranded" in the entry named above. A tmux server is reachable from
  any process that names it, so leaving it was never necessary, and measured it stranded the cancel
  past its whole grace window, because the dashboard that could reach the child was the one that had
  exited. The signal, the grace and the kill all go to the attested server now.
- **The probe inside the cancel reads `unwrap_or(TRUE)`** — removing the foreign-endpoint guard
  exposed an `unwrap_or(false)` under it, which made an unreadable probe mean "already gone" and
  wrote `cancelled` over a running job. `a_failed_probe_of_the_recorded_socket_counts_as_alive`
  caught it. One rule now: a probe that could not RUN counts as alive, everywhere.
- **A removal that cannot reach the child REFUSES, before anything is killed** — and this is the
  finding that overturned "removal fails in the safe direction". It does not fail to kill: it kills
  the NAMESAKE. Measured: with the row naming A and an unrelated same-named pane on B,
  `session --remove --yes` on B returned 0 "removed", killed B's pane, dropped the row and wrote a
  final `cancelled` naming B, while the intended child kept running on A. A row that is GONE still
  falls through to the unconditional kill, which is the case that rule was written for.
- **Two tests had their premises REVERSED, deliberately** — `a_receipt_with_no_socket_is_judged_on_
  this_dashboards_own_probe` and `a_recovered_child_with_no_recorded_endpoint_is_observed_here` both
  asserted that an absent record means "here". It does not; it means nobody knows. They are now
  `a_job_no_record_can_place_is_left_alone_and_said_so` (plus a retirement-only twin, because the
  cancel arm resolves its own endpoint and a mutation proved the cancel version pinned nothing) and
  `a_recovered_child_no_record_can_place_is_outcome_unknown`.
- **Cost accepted** — a legacy job row that no receipt can place is never retired automatically. It
  stays on screen, enabled, with a logged line naming it and saying `d` removes it. Retiring it
  would mean answering its parent from a server this build guessed, and that answer is final.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

