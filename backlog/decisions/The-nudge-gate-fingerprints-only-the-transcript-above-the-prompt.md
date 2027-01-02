---
id: decision-127
title: The nudge gate fingerprints only the transcript above the prompt
date: '2027-01-02T10:56:19Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — `src/tmux/activity.rs:189`, so two captures can be compared for byte-stability.
- **Evidence** — claude streams with no per-line busy marker and reads Idle for 13+ consecutive
  frames, which is why the two-capture compare exists at all.
- **Rejected** — including the footer. Its counters tick every second, so two captures would
  never match and a genuinely idle session would never be nudged.
- **Consequence** — the footer must stay excluded from the fingerprint.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

