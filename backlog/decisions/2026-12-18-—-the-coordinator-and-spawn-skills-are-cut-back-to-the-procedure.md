---
id: decision-189
title: 2026-12-18 — the coordinator and spawn skills are cut back to the procedure
date: '2027-01-02T10:57:31Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — after the scenario fixes, the coordinator skill was rewritten around its wake loop
  and cut from 1,803 to about 1,030 words; `pmtui-spawn` from 1,638 to 1,392. The blocker rules
  became a sixth wake step ("Block only when you must") instead of their own section; rationale
  sentences, background and repeated cross-references were cut. Every pinned phrase and every rule
  stays.
- **Why** — the human: "make the skill simple and focus on the procedure and how to work. avoid
  unnecessary guidance." Each fix round had added a sentence of explanation per finding.
- **Rejected** — trimming the worker skill in the same pass: it was rewritten and reviewed for lost
  rules earlier the same day, and its bulk is the two JSON schemas the tests pin.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

