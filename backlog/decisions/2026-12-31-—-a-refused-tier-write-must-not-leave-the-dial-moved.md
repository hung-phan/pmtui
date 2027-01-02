---
id: decision-305
title: 2026-12-31 — a refused tier write must not leave the dial moved
date: '2027-01-02T10:59:56Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `set_tier` writes `config.json` AFTER `set_enabled`, not before. Only the Autopilot
direction has a half that can be refused ahead of it; turning the dial to Standard writes the config
and nothing else, so its ordering is unchanged.

**Evidence:** **MEASURED 2026-12-31** by `pmtui-codex` on a real scratch registry — pause `alpha`,
hold `registry.json.write.lock`, ask for autopilot. Exit 3, `busy`, `changed:false`, and
`config.json` already said autopilot while the row stayed `enabled:false`. `Daemon`'s sweep returns
on `!p.enabled` before it reads the tier, so a row in that state is driven by nothing and says so to
nobody. The new test fails on the old order at the "dial was NOT moved" assertion (verified by
restoring it).

**Rejected: making the pair atomic under the registry lease.** It is the larger option and it does
not actually remove the window: `WriteLease::update` consumes the lease and saves, so a config write
either precedes it (today's bug) or follows it (the same residue, in the other file). The ORDER is
what decides which partial state is reachable, and the lease would only add exclusion this call does
not need.

**Consequence:** the reachable failure is now `enabled:true` with the dial still Standard — a running
session its human drives, which is an ordinary visible state and is what asking again fixes. The old
order could only produce a row that looks driven and is not. The one-direction rule is untouched:
`lifted` still runs for Autopilot alone, so turning autopilot off never resumes a paused row.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

