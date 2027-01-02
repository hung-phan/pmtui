---
id: decision-203
title: 2026-12-20 — a batch is answerable from the dashboard one stop at a time
date: '2027-01-02T10:57:48Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the dashboard answer path is left as it is: `begin_answer` targets
  `view.stops.first()`, and a person answers a batch one stop at a time.
  `both_stops_of_a_batch_are_answerable_from_the_dashboard_in_turn` pins the whole sequence.
- **Why** — the open question was whether a two-stop batch can DEADLOCK in the UI. Only a pmd tick
  retires an answered stop from `open_stops`, so the worry was that `s` would keep re-offering the
  first question and the sibling would never be reachable. Measured: it is reachable.
  `on_blocked`'s partial branch retires the answered stop WITHOUT nudging, and the next `s` then
  targets the sibling. Both answers land in one `answers.json`, which is what closes the batch.
- **AND THE REAL GAP IS A RENDERING ONE, which this test does not close.** Nothing on the row, the
  overlay or the keybar says how many decisions are open. Between an answer and the next tick, `s`
  re-offers the same question, so a person who answers, sees "needs you" again and gets the same
  question back cannot tell whether they are stuck or whether a second decision waits behind it.
  `view.stops.len()` already has the number. → `docs/review-backlog.md`.
- **Rejected** — making the overlay skip to the next UNANSWERED stop, which would need the dashboard
  to read `answers.json` and decide what pmd has not yet retired; that is pmd's judgement, and a
  dashboard guessing it would re-introduce the split-brain the ownership rule exists to prevent.
  Also rejected: having the dashboard retire the stop itself — only pmd writes the ledger.
- **Consequence** — answering the same stop twice before a tick is harmless: the latest answer wins
  (`latest_answer_wins_when_a_stop_was_answered_more_than_once`) and the overlay shows which question
  it is offering. Mutation-verified: targeting `stops.last()` instead reddens the new test.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

