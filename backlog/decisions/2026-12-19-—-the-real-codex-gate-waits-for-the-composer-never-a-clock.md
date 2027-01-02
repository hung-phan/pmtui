---
id: decision-196
title: 2026-12-19 — the real-codex gate waits for the composer, never a clock
date: '2027-01-02T10:57:39Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `a_real_codex_turn_writes_its_conversation_id` polls the pane for codex's composer
  placeholder before it types, and polls again for the typed text before it submits. A dialog on the
  pane FAILS the gate with instructions; the test never answers one.
- **Evidence** — measured on the devbox against codex 0.179: the old fixed 12-second sleep typed
  into whatever was on screen. The composer appears first and codex's "Hooks need review" dialog
  arrives AFTER it, so the literal text went to the dialog, which ignores letters, and the blind
  `Enter` answered it. The gate then failed for 192 seconds with an empty composer, `Context 0% used`
  and `turns: None` — a report that reads exactly like the missing-id bug the gate exists to catch.
  It failed identically on `main`, so it had been diagnosing nothing for as long as the dialog existed.
- **Rejected** — a longer sleep (the dialog is not a race, it is a gate); answering the dialog to get
  a green run, which is the one thing `docs/DESIGN.md` "Trust boundaries" forbids; and skipping
  instead of failing, because a gate that goes quiet when blocked teaches people to ignore it.
- **AND IT GRADED THE BUG AS A PASS.** The gate broke out of its wait on the FIRST id to appear and
  then asserted `turns >= 1`. Unguarded, the first id is the title thread's, which parses fine, so
  both assertions passed on the broken code. It now asserts `turns == Some(1)` after waiting out
  `SETTLE` for a second byte — the assertion alone was not enough, because the title's notify can
  land after the count is read, which made one mutation run pass and another fail.
- **EVERY ENTER IS RECHECKED, not just the draft.** A dialog can open between the draft check and the
  keystroke, so each `Enter` first asks the product's own `classify_dialog` and fails if a dialog is
  there. Teardown is a `Drop` guard: before it, an `assert!` firing on a blocked startup left a live
  codex and a scratch tmux server behind — the very asserts most likely to fire.
- **Consequence** — the gate now says which dialog blocked it, and the human answers it once in their
  own codex. The second `Enter` matches what every production pane write does on codex.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

