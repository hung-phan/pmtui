---
id: decision-125
title: Codex's startup trust dialog gets its own recogniser
date: '2027-01-02T10:56:17Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — `src/tmux/dialog.rs:397`, anchored on its literal question, with no footer
  check.
- **Evidence** — its `?` sits MID-LINE in a wrapped paragraph, which is exactly why the general
  rule cannot see it, and no sandbox or approval flag skips the dialog.
- **Rejected** — requiring a footer: the anchor is already dialog-only, and a reflowed footer
  would only add a way to MISS it. Also rejected, as policy: auto-approving trust. Recognising
  is all this does — a human makes the trust decision (`docs/SPEC.md` §7 "Who Decides, and
  Safety").
- **Consequence** — never auto-approve codex directory trust.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

