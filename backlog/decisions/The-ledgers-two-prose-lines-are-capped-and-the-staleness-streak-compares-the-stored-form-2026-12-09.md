---
id: decision-49
title: >-
  The ledger's two prose lines are capped, and the staleness streak compares the
  stored form (2026-12-09)
date: '2027-01-02T10:54:54Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Daemon and job engine" group in `docs/decisions.md`.

- **Decision** — `dispose_report` stores `last_status`/`last_plan` through `cap_detail`, like every
  sibling copy of the same text, AND the FO-1 stale-plan comparison reads the STORED form.
- **Evidence** — they were the only worker-authored strings the ledger kept unbounded, while the
  feed capped at 2000 chars, the turn trace at 240, the decider audit at 400 and a status line at
  200. These two carry the highest recurring cost: `persist_run` rewrites the ledger on every
  `BUSY_RECHECK_S` hold and `compose_nudge` renders them verbatim into every heartbeat, re-injecting
  them into the agent's own context on each wake.
- **The backlog row's premise was WRONG and the fix deviates from it.** The row said the streak
  compares the raw report fields so capping at store time could not affect it, and prescribed
  capping storage alone. That would have BROKEN the streak: `cap_detail` one-lines
  unconditionally, so a stored `"wire it then test"` could never equal a raw `"wire it\nthen
  test"`, and no multi-line prose could ever accrue staleness again. Found by review of the fix,
  not of the row.
- **Consequence** — two statuses longer than the cap that differ only past it now compare EQUAL, so
  the streak can accrue on genuinely changed prose. That needs a >2000-char status and is the
  accepted cost of bounding. On upgrade, a ledger holding an uncapped value mismatches once and
  resets the streak to 0; it self-heals on the next report.
- **AND `situation.status` IS CAPPED TOO**, which was not in the row. `marker_already_disposed`
  compares it against the RAW `report.status`, so the two forms must not both be live — that reader
  is reached only with no `last_marker_revision`, which `dispose_report` always sets before writing
  a situation. Anything that ever writes a situation without a revision turns this into a duplicate
  escalation; the field's own doc names that reader.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

