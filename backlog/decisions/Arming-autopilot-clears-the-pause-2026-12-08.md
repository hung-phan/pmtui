---
id: decision-69
title: Arming autopilot clears the pause (2026-12-08)
date: '2027-01-02T10:55:15Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `session_ops::set_tier(.., Tier::Autopilot)` writes `registry.enabled = true` as
  well as the dial. ONE DIRECTION ONLY: `--tier standard` must not resume a paused row.
- **Why** — `pause` writes BOTH switches (`enabled: false` AND the dial back to Standard), so after
  `p` a row is paused and Standard. The dashboard's local `m` captures `paused` and calls
  `set_row_enabled(id, true)` on its way into Autopilot; the DELEGATED path sent only
  `--tier autopilot`, so a far row came back Autopilot-with-`enabled: false` — and `Daemon`'s sweep
  returns on `!p.enabled` BEFORE it reads the tier, so nothing drove it and the status said
  "autopilot on". Found by a repo-wide review of the commit that introduced the delegated goal.
- **Rejected** — refusing the flip on a paused row, which the reviewer proposed and which is also
  defensible. It would make the REMOTE path disagree with the local one, where `m` unpauses; and a
  local-versus-remote divergence is the defect class an earlier review had already caught in this
  same feature. Pausing writes both switches, so arming writes both: the surfaces then agree and no
  new verb is needed.
- **Evidence** — `arming_autopilot_unpauses_the_row_and_disarming_does_not` covers both directions.
  One EXISTING test had to be reordered: its setup paused the row and then set the dial, which this
  change silently undid — the shape of a test that passes while testing nothing.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

