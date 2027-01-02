---
id: decision-186
title: 2026-12-18 — the worker skill leads with one per-wake procedure
date: '2027-01-02T10:57:27Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `skills/agent-manager-worker/SKILL.md` opens with "Each wake, in this order": eight
  numbered steps (read the nudge, handle pending context, reload the checkpoint, reconcile slow
  work, do the work writing the marker at each decision point, save the checkpoint, report, then
  continue or stop by `state`). The rules follow as reference sections in ASD-STE100 style: short
  sentences, one instruction each, lists for conditions, no semicolons. No rule was removed.
- **Why** — the human asked to simplify the worker skill with the ASD-STE100 skill and make the
  procedure easy to understand. The old file put the rules in prose order, so the per-wake order
  had to be assembled from six sections.
- **Evidence** — an independent review of old against new found eleven weakened or lost rules
  (e.g. "safe to continue with nobody attached" became "can continue", "unavailable, refused"
  decisions, "automatic" escalation, an unconditional checkpoint reload, the marker at each decision
  point inside the work step); all restored. Every phrase the skill tests pin is kept.
- **Rejected** — rewriting the JSON schema comments (they are the wire contract the tests pin).
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

