---
id: decision-165
title: 2026-12-17 — the author of a part does not grade it
date: '2027-01-02T10:57:03Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `pmtui-spawn` gains a prose section: for a part whose result matters, dispatch a
  second job that wrote none of the work, whose Message names the author's `work.branch` and whose
  first summary line is `verdict: pass` or `verdict: fail`. The author's part stays open until the
  verdict is read. `docs/SPEC.md` now says the check MAY be its own part.
- **Why** — three documents already require each part to name its acceptance
  (`skills/pmtui-spawn/SKILL.md`, the coordinator skill, `docs/SPEC.md`) and none of them says WHO
  runs it, so the default was the author, whose only channel is a `done` receipt meaning "the run
  said it succeeded". KiroCrew reached the same rule the hard way
  (`spec_prompts.py:325-342`: "Done means someone other than the author used it").
- **Rejected** — a numbered step. `spawn_skill_numbers_the_job_procedure_then_restarts_for_the_
  session_form` pins the job procedure as exactly 1-7 then 1-5, and a check is not part of every
  dispatch.
- **Rejected** — a retry policy in the coordinator skill. `src/skills/tests/coordinator.rs` asserts
  that skill does not restate the spawn skill's outcome vocabulary.
- **Evidence** — the new assertions in `src/skills/tests/spawn.rs`; `plain_language.rs` holds the
  section to ASD-STE100 (one instruction per sentence, 20 words, no em dash).

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

