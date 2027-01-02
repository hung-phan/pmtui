---
id: decision-218
title: 2026-12-22 — a status line that never stops writing is not a diagnostic
date: '2027-01-02T10:58:06Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** A held spawn request is announced on the pass where the held COUNT CHANGES, not on
every pass, and `discover_spawn_requests` calls `record_status` exactly ONCE. The line points at the
log (`a receipt cannot be read — see the log`) rather than naming a repair.

**Evidence.** An independent review measured the first version: `record_status` de-dupes only against
the LAST line it logged, so writing the `deferred` string and the held string in one pass made each
look new to the other and appended BOTH — four lines a second at `REFRESH_MS = 500`, about 330
bytes/s. `status_log` keeps 1 MiB over three generations, so ALL THREE are overwritten in two to
three hours. The per-request `note_once` line is the only record of WHICH receipt is held and WHY —
the status line carries a count and no reason — so the change's own diagnostic was evicting the
diagnostic that was already there. Measured with a probe over four `discover` passes: four deferred
lines and four held lines where the same passes previously wrote one.

**And it squatted the screen.** Nothing in `refresh` writes `self.status` after
`discover_spawn_requests`, so a line rewritten every pass is the last writer every frame. A hold does
not self-resolve — that is the argument for ranking it above a slot wait — so it erased every other
status the dashboard produced, every 500 ms, until a person intervened. `after_input(true)` skips one
refresh, so a keystroke's own feedback survived its own frame and went at the next idle tick: a
draft-kept notice, gone in half a second. `deferred` is a weak precedent for writing every pass,
because it clears itself when a child exits.

**Why the wording stopped naming the repair.** `hold_reason` fires for `Unsupported` AND `Unreadable`,
and only the first is answered by a newer pmtui. Two of the three fixtures the broker test drives are
`Unreadable` — truncated bytes, and a receipt naming another request — which no upgrade can parse. The
first wording said "by this build", and the new assertion locked that misdirection in for all three
fixtures. A person reading it on a truncated receipt would have upgraded and found the hold still
there.

**Alternative rejected.** Dropping the on-screen report and relying on `note_once` alone: that is the
state the dogfooding found, where a person watching rows sees a request that never starts and nothing
says why. Also rejected: reporting every pass and de-duping inside `record_status` on a longer
history, which makes one caller's bug every caller's problem.

**Consequence.** `SpawnState::held_reported` is the only memory of what was announced, so it resets
with the process: a dashboard restarted while a hold stands announces it once more. That is wanted —
the person who just started it has not seen the line.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

