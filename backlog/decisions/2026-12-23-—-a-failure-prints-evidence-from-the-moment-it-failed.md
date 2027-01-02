---
id: decision-232
title: 2026-12-23 — a failure prints evidence from the moment it failed
date: '2027-01-02T10:58:23Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `autopilot_dial`'s `fx.up` / `rows_up` / `turned_on` assertions print a pane captured
at their own stage, and `ui_gallery::await_pane` reports every distinct pane its poll saw instead of
one capture taken after the wait failed.

**Evidence, and it invalidates a diagnosis already in this repo.** `autopilot_dial` printed
`off_pane` for all four early assertions, and `off_pane` is captured after
`sleep(CADENCE_S * 5 + 10)` — 35 seconds. `pmtui-codex` corrected my first wording: that sleep runs
UNCONDITIONALLY, not only once those assertions pass. What short-circuits on a false is the later
STAGES, so nothing meaningful happens during those 35 seconds and the pane printed for a `turned_on`
failure is at best that stale. `docs/review-backlog.md` called a
pane from one such failure "the one piece of evidence still worth its weight" and read it as "pmd
nudge text where `a-loop → Autopilot` belonged". That reading was never supportable.

`await_pane` polled `capture_tail` every 100 ms for five seconds and dropped all fifty, then
captured once more after the wait failed. A failure therefore could not distinguish "never rendered"
from "rendered, then scrolled away" — which is exactly the question three refuted hypotheses spent a
CI failure trying to answer.

**Neither is a behaviour change, and both are the cheapest kind of fix there is**: the instrumentation
already ran and the evidence was being thrown away. Same shape as `PM_TEST_TRACE`, which was
implemented, documented as load-bearing, and switched on nowhere — though it is not FREE, as I first
claimed: `pmtui-codex` points out it spawns a `list-sessions` per sweep even on a green run. Cargo
only PRINTS captured stderr for a failing test; the probe itself still runs.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

