---
id: decision-204
title: >-
  2026-12-20 — the answer overlay renders the stop it submits, and says when
  that stop is gone
date: '2027-01-02T10:57:49Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `App::answering_stop` is the ONE lookup behind the open overlay: the stop
  `begin_answer` captured, re-found in the current selection. The renderer, the option cursor and
  `submit_answer` all read it, and a new reader goes through it rather than past it. When the
  captured stop is gone the overlay says so instead of drawing whatever took `stops.first()`, and
  the keybar sheds `Submit` on that frame — a chip for a key that can only refuse is a lie, and it
  is clickable.
- **"Gone", not "answered"** — the notice says "that question is no longer open", and
  `submit_answer`'s status agrees. An answer is one cause among several: a park replaces
  `open_stops` wholesale, autopilot going off empties it, an unreadable ledger renders no stops, and
  a removed row moves the selection to a neighbour.
- **Why** — a peer review drove the real dashboard and broke the previous arrangement: answer A,
  reopen A, then let the scheduler retire A while the overlay is up. `render/answer.rs` drew
  `stops.first()` while the keys and the submit targeted the captured id, so the frame changed to B
  and B's options over A's draft, and Enter answered "that question is already answered — nothing was
  sent" with only A in `answers.json`. The reply typed against the displayed question was discarded.
  Mutation-verified both ways: restoring `stops.first()` in the renderer reddens
  `both_stops_of_a_batch_are_answerable_from_the_dashboard_in_turn`, which now holds the overlay OPEN
  across the retirement and asserts B's question is absent.
- **Corrects "a batch is answerable from the dashboard one stop at a time" (2026-12-20), twice** —
  that entry called the remaining gap a missing COUNT. The count was never missing: the preview head
  already prints "N decisions" (`render/preview/head.rs`) and the stops block reserves a row for
  every sibling and counts the rest (`render/preview/stop_block.rs`). Measured at 150x45 on the test
  fixture: "⧗ waiting 57y · 2 decisions", then a `stops` block naming stop-a with its question and
  option. The same entry claimed a row needs a LIVE TERMINAL before open stops surface at all. It
  does not — that fixture has no terminal and no pmd, and renders `needs you` with both stops. What
  the tmux session actually showed was a hand-written ledger fixture that was wrong.
- **And the pane-dialog arm clamps too** — `resolve_answer` read `options.get(choice)` unclamped
  where the marker-stop arm beside it and the renderer both clamp, so a cursor past the end refused
  a dialog whose chosen option was drawn under it. Unreachable today (a pane-dialog stop's option
  list never shrinks under its own id), and clamped anyway rather than filed: render and submit
  disagreeing is the defect this overlay was just fixed for.
- **Rejected** — deleting `answering_stop`'s `None` arm, which is unreachable in production (every
  path into `UiMode::Answering` sets the id, including `submit_answer`'s three reopens). Measured at
  18 failing tests, every one of which builds the mode by hand. The arm stays with a `shortcut:`
  note naming the structural fix: move the id INTO `UiMode::Answering`, and the fallback goes with
  it. Also rejected, for the same reason it was rejected in the entry below: having the overlay skip
  to the next unanswered stop.
- **Consequence** — a count would not have fixed anything, and a person who answers and sees the same
  question again is reading an honest frame, not a stale one.
- **A second review caught the first version of THIS entry claiming the submit already read the
  helper when it still hand-rolled a byte-identical copy.** Two copies of that lookup is exactly how
  the defect arose, so the claim mattered more than the duplication: the next edit to the rule
  (pinning the row by `(host, id)`) would have reached the renderer and not the submit. Fixed, and
  the test's doc comment now names WHICH of its assertions bind the renderer — only the two
  `screen.contains` checks do, measured by deleting them and reverting the fix to a green run.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

