---
id: decision-158
title: >-
  2026-12-11 — a driven row's preview does not promise a launch while pmd is
  down
date: '2027-01-02T10:56:55Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the empty preview of a driven row with no terminal reads `pmd is not running — r
  restarts it` once the probe has read `Down` for `DAEMON_DOWN_DISARM_SAMPLES` probes in a row, and
  keeps `pmd is starting the agent` before that and when pmd is `Up` or `Unknown`. A paused driven
  row reads `paused — Enter resumes it`. `preview_log_source` takes a `Drive` enum.
  `turn_autopilot_on` restarts the liveness watch after its `ensure_daemon`, as the arm paths do.
- **Why** — found using the dashboard: the gallery's main screen said `pmd DOWN` in its header and
  `pmd is starting the agent` in the preview of the same selected row. With pmd down nothing starts
  it, so the preview promised a launch that never comes. Enter already refused this way only when
  pmd is up (`enter.rs`).
- **Why `r`** — `restart_agent` runs `ensure_daemon` for a driven row and proceeds when pmd was
  already down. Enter does not when a conversation is on record: it opens a local chat instead.
  For a PAUSED row it is the other way round: `r` refuses ("resume it first") and Enter resumes
  the row and starts pmd.
- **Why a run of samples** — an independent review found the first cut read ONE `Down`. The probe
  is cached 3s, and right after `m` or `r` it can read the lock before the new pmd takes it, so
  the preview said `r restarts it` over a pmd that was booting, and a second `r` would restart it.
  The auto-disarm already refuses to act on one sample (`armed_wait_decision`), and this uses its
  count.
- **Rejected** — `Unknown` as down: a failed probe must not claim either state (`DaemonLive`'s own
  rule). The longer wording `…, so nothing starts this agent — r restarts it` was cut before its
  key at 100 columns in the gallery, which drops the one actionable part.
- **Evidence** — `the_empty_log_placeholder_does_not_tell_an_autopilot_row_to_press_m` checks pmd
  up, one down sample, a full down run and a paused row, and fails with the streak rule, the cache
  key or the paused branch removed. `scripts/pmtui-dogfood.sh --sizes
  80x24,100x28` draws the whole message at both sizes.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

