---
id: decision-32
title: Three skills compose, none repeats another, and all are in STE100
date: '2027-01-02T10:54:36Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `skills/` holds the shipped text, embedded by `src/skills.rs` and installed
  into a project root at launch. `agent-manager-worker` is the heartbeat, `pmtui-spawn` is one
  dispatch, `agent-manager-coordinator` is the standing loop. Every skill is written in
  Simplified Technical English (ASD-STE100): one instruction per sentence, 20 words at most, no
  metaphor, no em-dash aside; a technical name is kept and DEFINED on first use.
- **Evidence** — the coordinator skill predates `--session`, so it told a coordinator that a
  conversational part "is not ready to dispatch" — true only of a job, which cannot be asked
  anything — and its collect step read `spawn --status` alone, where a session child sits at
  `ready` for as long as it lives. In the JOB vocabulary that means "still running", so the loop
  would have waited for a result that never comes: the one mistake the whole exit-code surface
  is shaped to prevent. STE100 is not a style preference — the reader is an LLM reading a
  procedure, and the files had drifted into 40-word sentences with stacked clauses.
- **Rejected** — restating the spawn skill's outcome vocabulary in the coordinator (two copies
  drift; a test asserts it does not). A word blocklist in the linter: that is judgement, and
  judgement belongs in review, so `src/skills/tests/plain_language.rs` enforces only sentence
  length and the em dash, across all six.
- **Consequence** — the star topology survives as a stated DECISION rather than a fact: a job
  could not be reached at all (no `ManagedEnv`), a session child can, and the reason to keep
  results flowing through the hub is that nobody watches two children talking. When a rule's
  wording changes, the test that pins it changes in the same commit.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

