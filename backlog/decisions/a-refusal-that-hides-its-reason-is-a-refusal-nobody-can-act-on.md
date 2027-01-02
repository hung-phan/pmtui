---
id: decision-323
title: a refusal that hides its reason is a refusal nobody can act on
date: '2027-01-02T11:00:20Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2026-12-31. `schedule_refusal` and `scheduler::fire` formatted a read failure with `{error}`. The
outermost context on those errors is `parse <path>`, so the line named the FILE and threw serde's
own sentence away.

**Measured on a live fleet.** Five consecutive scheduled firings failed, each writing a receipt that
said only: `the schedule list could not be read (parse .../registry.json.schedules.json)`. The file
was valid JSON and the installed `pmtui` parsed it correctly on demand, so the message actively
pointed AWAY from the cause: the reading process was a `pmtui broker --drain` started before the
binary was replaced, running pre-cron code against a schedules file the new dashboard had rewritten
in cron form. `{error:#}` would have printed that in the first receipt.

**Chosen.** `{error:#}` at all three read-failure sites, plus the hint from "a process that predates
its file should say so", which names exactly that cause. Pinned by
`an_unreadable_schedule_list_says_what_was_wrong_with_it`, whose fixture is valid JSON of the wrong
SHAPE — the case `{error}` cannot tell apart from a truncated write.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

