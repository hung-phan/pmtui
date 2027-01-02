---
id: decision-11
title: The status bar and the row agree about a dead pane
date: '2027-01-02T10:54:15Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `status_category` buckets a row whose terminal is KNOWN gone as idle, on either
  machine. The local arm also requires `agent_working == Some(false)`.
- **Evidence** — the UI gallery's own 120x32 frame: `active-build` and `working-tests` drew
  `○ offline` while the bar said `● 2 running · ○ 8`. The `Running | Working | Monitoring` arm reads
  the POSTURE alone, and an agent-loop ledger freezes `Running` when its pane dies, so the bar
  counted work that had already stopped. After the fix the same frame reads `● 0 running · ○ 10`.
  `an_offline_row_is_never_counted_as_running` pins `row_offline` and `status_category` together and
  was checked by reverting the arm.
- **Why the remote-only form was there** — the previous entry argued a local row always arrives with
  `agent_working == Some(false)` from `merge_activity`, so the general form would only churn
  fixtures. The first half is right and is exactly what the local conjunct now tests; the conclusion
  was wrong, because the POSTURE arm below never consults that field.
- **Rejected** — dropping the local conjunct, so liveness alone decides. It re-buckets every fixture
  that leaves `agent_working` unset: measured at 8 failures across `board`, `chrome`, `display` and
  `rows`, and the first repair (defaulting the shared `view()` helper to `session_live: true`) moved
  the breakage to 8 DIFFERENT tests, including `fork_refusal` refusing `f` on a paused card. The
  conjunct is what `refresh` actually produces for a missing pane, not a second opinion about
  liveness.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

