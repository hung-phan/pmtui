---
id: decision-121
title: '`--session` asks for a teammate, and the request alone decides the kind'
date: '2027-01-02T10:56:12Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Spawn, children and the broker" group in `docs/decisions.md`.

- **Decision** — `--session` stages an interactive child with a `ManagedEnv`, carrying the
  Message as a first turn with no job preamble, messageable at once and retired by nobody. A
  row's `launch.kind` is written from `args.kind`; a request that names no kind asked for a JOB.
- **Evidence** — the chat path was built in v1 and `launch_child` still had both arms; what
  made the interactive one unreachable was `stage()` hard-coding `LaunchKind::Job`. So the flag
  is the request reaching a decision the broker already knew how to make.
- **Rejected** — making `LaunchKind`'s own default (`Chat`) the request default. Both defaults
  are right and opposite: an old ROW was staged by v1, when every staged child was interactive,
  while an old REQUEST came from a build whose only form was the job.
- **Consequence** — `SpawnArgs` must keep SKIPPING the field on the wire for a job, so every
  existing request hashes byte-identically — the hash is fixed at staging and matched on
  recovery, so a field that changed those bytes would orphan a child staged by the previous
  build. The receipt carries the kind, because it outlives the request file and is what a later
  `--cancel` reads.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

