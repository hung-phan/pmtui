---
id: decision-230
title: 2026-12-23 — a stub that keeps drawing a dialog is not a stub
date: '2027-01-02T10:58:21Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** The multi-choice stub in `tests/integration/job_scheduler.rs` clears the screen and
prints `submitted` when the selection lands, instead of leaving the drawn dialog frame up for the
five seconds it then sleeps.

**Evidence.** `sweep_until` ticks, THEN checks `done()`, then sleeps 300 ms. So if the stub has not
yet written the selection file when `done()` is first checked, the next tick re-read a pane still
showing a live dialog and could escalate over `last_status`. A real agent stops drawing its dialog
the moment it is answered; the stub did not.

**The risk was named and then MEASURED rather than deferred.** The subagent that found this flagged
that if the "options 2, 3" audit were written by a post-submit tick re-reading the pane, clearing the
frame would turn a flaky test permanently red. It is not: the single test passed 6 of 6 runs with the
change. That was ten minutes of measurement against a caveat that would otherwise have sat in the
backlog indefinitely.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

