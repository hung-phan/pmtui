---
id: decision-109
title: A boot-window test drives the probe cache instead of racing it (2026-12-09)
date: '2027-01-02T10:55:59Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `armed_drain_keeps_waiting_through_a_slow_daemon_boot` forces each fresh sample
  with `expire_daemon_cache` and asserts every streak below `DAEMON_DOWN_DISARM_SAMPLES` keeps the
  arm, instead of looping 20 drains and asserting the streak is 1.
- **Evidence** — `DAEMON_PROBE_TTL` is 3s and each drain is a registry load, a config read, a
  ledger read and a tmux probe. On a loaded machine 20 of them outrun 3 seconds, a second sample
  lands, and the test fails — and at 4 samples it would have disarmed, so the whole test depended
  on the timing, not just one assertion. Observed under the full suite. The test's own comment said
  the behaviour it guards exists so an honest give-up does not "become its own false alarm on a
  loaded machine"; the test was that false alarm.
- **Consequence** — it now covers MORE than the loop did: every streak below the bound rather than
  only the first. Red on revert for an edit to the COMPARISON.
- **AND IT GUARDS ITS OWN VACUITY**, because the first cut did not. `2..DAEMON_DOWN_DISARM_SAMPLES`
  is an EMPTY range for any bound of 2 or less, so lowering the CONSTANT skipped the entire body
  and left one assertion standing. Review measured it: with the bound halved the whole 1507-test
  bin suite was green, so nothing in the repo caught it — every sibling test derives its
  expectations from the constant too. A `ran` counter makes that a failure, and
  `the_disarm_window_is_the_nine_seconds_its_doc_promises` pins the tuned number against the
  duration its doc names, which is the only thing that was holding it.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

