---
id: decision-135
title: >-
  The authority floor reads the whole question, and `question` stays the row the
  pane drew (2026-12-09)
date: '2027-01-02T10:56:28Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — `PaneDialog` carries `wrapped_from`, the rows the question continues from;
  `authority_text()` joins them to `question`; and all FOUR floor call sites ask about that rather
  than `question`. `question` itself is unchanged, so stops and the preview still show what the
  pane drew.
- **Evidence** — tmux reports a wrapped question as two rows, and the CONTINUATION row is the one
  that ends in `?`, so `classify_dialog` anchors its scan there and the head row sits above the
  anchor. `Shall I publish the change to the / upstream mirror now?` therefore carried no marker in
  `question`, and with `AutoFlow` plus `DelegableChoice` the decider answered a publish prompt.
  Proven red-on-revert: with `authority_text()` returning `question` alone, the three tests that
  assert the floor's INPUT fail and 1345 pass. The two that assert an ABSENCE pass either way, which
  is correct and is why the count is three rather than five.
- **Why not the three options the backlog row listed** — all three were aimed at JOINING the
  capture: a second `capture-pane -J` at `drive.rs` (one extra tmux call per tick per session, and
  two captures that can disagree), a width-based join inside `classify_dialog` (needs the pane width
  and falsely joins a line that merely fills it), or accepting the limit. None was needed. The
  defect was never that the dialog goes unrecognised, because it IS recognised; it was that the
  floor was asked about a fragment. `classify_dialog` already assembled that head row for
  `dialog_context_hash`, so the fix carries it rather than re-deriving it.
- **Why the floor's rule is NOT the identity rule** — the first cut shared one predicate for both
  and an independent review broke it in two ways, measured. Reading ONE row above closed the hole at
  two rows and left it open at three: at 48 columns the example above needs three rows, and at 40 it
  returned `production` from the one row that was read, so the gate looked closed while it was
  passing on where the words happened to land. And because the window drops blank rows before the
  lookup, "the row above" meant the nearest non-empty row however far above, so an agent's own
  `I reset the worktree before measuring.` put `reset` in front of the floor and closed the gate on
  a harmless menu — which persists `dashboard_answerable = false` and sends the human to tmux.
  So `wrapped_question_rows` walks up to `DIALOG_MAX_WRAP_ROWS` rows and stops at a row ending in
  `?`, `.`, `!` or `:`, while `dialog_heading` keeps its single-row, sentence-accepting rule for
  `dialog_context_hash`. Widening the hash would move every dialog identity, and a stop parked by an
  older build reconciles by it.
- **Consequence** — there were FOUR call sites, not the one the row named: `drive.rs`, `stops.rs`'s
  `dashboard_answerable_dialog`, and both gates in `dialog_advice.rs`. Fixing one would have left
  the same gate open on three paths. TWO residuals are recorded in `docs/review-backlog.md`, and one
  of them is a safety residual rather than a display one: the decider is still handed `question`
  (`dialog_advice.rs:63`), so a dangerous act whose verb is not in `HARD_FLOOR_MARKERS` reaches the
  model with its subject removed.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

