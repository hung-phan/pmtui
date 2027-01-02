---
id: decision-126
title: A blocking dialog needs all three parts, scanned backwards
date: '2027-01-02T10:56:18Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — `src/tmux/dialog.rs:153`: a `?` line, a near-by numbered option block, and an
  `Esc to cancel` footer, close together, scanned from the end.
- **Evidence** — all three together are what keep ordinary prose out; a false dialog escalates
  a healthy session. Scanning backwards gets the live dialog rather than an older one still on
  screen.
- **Rejected** — widening these rules to admit trust dialogs.
- **Consequence** — trust dialogs are separate phrase-anchored exceptions.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

