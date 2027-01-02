---
id: decision-40
title: The persistent REPL launches with no prompt, and splits create from resume
date: '2027-01-02T10:54:45Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Worker launch and the codex identity" group in `docs/decisions.md`.

- **Decision** — `src/worker/launch.rs:272`: Auto permission mode, with a create-vs-resume split
  per engine.
- **Evidence** — `--session-id` CREATES and ERRORS if the id exists, so a relaunch or an adopted
  seed MUST use `--resume`. Without Auto mode the first tool call raises an in-pane dialog
  nobody answers, which classifies Busy and ends as a bogus "wedged" Stuck.
- **Rejected** — one launch shape for both cases.
- **Consequence** — never create on a known id.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

