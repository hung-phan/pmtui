---
id: decision-47
title: The nudge takes the checkpoint path it is given (2026-12-09)
date: '2027-01-02T10:54:52Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Daemon and job engine" group in `docs/decisions.md`.

- **Decision** — `LoopNudgePromptInput` carries `checkpoint_path`, filled from
  `ProjectPaths::checkpoint()`, instead of the renderer rebuilding it as
  `marker_path.with_file_name("checkpoint.json")`.
- **Evidence** — `ProjectPaths` owns that filename. The two agreed only because `needs_you()` is a
  sibling of `checkpoint()`, and the firewall tests assert the rendered PROSE rather than the
  path's provenance — so moving the checkpoint would have silently named the agent a path
  `pmd checkpoint` cannot read, with every test still green.
- **Consequence** — no emitted byte changes, so no test here can be red on revert; what the new
  test pins is that the renderer uses its argument. Its 8th parameter would have tripped
  `too_many_arguments`, so the constructor is gone and callers use a struct literal — named fields
  at a call site being what that lint is for. A lint suppression bought by a byte-neutral change is
  not worth having.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

