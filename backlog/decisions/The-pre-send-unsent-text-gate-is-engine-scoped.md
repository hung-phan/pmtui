---
id: decision-131
title: The pre-send "unsent text?" gate is engine-scoped
date: '2027-01-02T10:56:24Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — the pre-send gate asks "is ANY unsent text showing?" — a different question
  from the submit proof, with no text to compare against — and asks it only of the row's own
  engine. `SendTarget::engine` (`src/bin/pmtui/send.rs:21`) exists for that one reason.
- **Evidence** — asked blind it BROKE sending on claude in v0.1.15. `is_codex_composer`
  (`src/tmux/activity.rs:408`) matches any line beginning `›` that is not a numbered option,
  anywhere in the 40-line window, so a blockquote or a quoted prompt in claude's own transcript
  read as an unsent draft — and a transcript does not change, so the condition never cleared
  and the human could not send at all.
- **Rejected** — a structural answer for both engines, or failing closed on an unstyled
  capture. Claude's box is found STRUCTURALLY (`claude_draft_in_box`,
  `src/tmux/send_gate.rs:146`, between two rules); codex's is found by a GLYPH, which is only a
  composer on a codex pane. On an unstyled capture the codex question answers "no draft" on
  purpose: failing closed is a refusal on pane CONTENT, the pane does not change, and the
  real-tmux dispatch acceptance (a stub agent printing a plain `› Ready`) was refused forever
  while the unit suite stayed green. Only a styled capture can tell codex's dim placeholder
  from typing, and production always passes one.
- **Consequence** — a glyph predicate is engine-scoped or it is a false positive. The gate
  exists because a refused send is retried under the same arguments, and a retry blind to
  codex's stranded draft would paste onto it.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

