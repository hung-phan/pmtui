---
id: decision-86
title: >-
  The send gate and the listing ask different questions of the same pane
  (2026-12-08)
date: '2027-01-02T10:55:34Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `tmux::pane_is_executing` answers "is the agent working?"; `classify_pane_styled`
  keeps answering "may I type here?". `run_list` calls the first. Executing means: the capture has
  content, there is no dialog, and `classify_with` says `Busy`.
- **A DRAFT IS NOT ONE OF THE EXCLUSIONS**, and the first cut wrongly made it one. The gate checks
  for a draft because typing over a person's half-written message destroys it — but claude keeps its
  composer on screen and QUEUES typed input for the whole turn, so a draft above a streaming
  transcript is the ordinary case, and excluding it called a plainly working agent idle: the very
  symptom this predicate exists to fix, reintroduced in a narrower form. It also bought nothing for
  the idle case, because a drafted box IS an `is_prompt_row`, so an idle drafted pane already
  answers `Idle`. A review established that by deleting the branch and watching every test stay
  green — the branch's only reachable effect was the false negative.
  `a_draft_above_a_streaming_transcript_is_still_work` is what fails if it comes back.
- **Why** — the listing read the GATE's verdict, where a dialog and a human's unsent draft are both
  `Busy` because typing into either destroys something. Neither is work. So a row sitting on a
  permission question — or one whose human typed and walked away — reported a working agent, and the
  frozen-ledger correction then overwrote its real `needs you` with `working`: the row that most
  needed a human was the one that stopped asking.
- **Found by review**, in the same family as the blank capture above and fixed in the same way: the
  empty-capture guard moved INTO the predicate, so one function now owns every "that is not work"
  case and the listing cannot drift from it.
- **Consequence** — a dialog or a draft now arms the 400 ms fingerprint recheck instead of being
  called work. A dialog's screen is static, so it stays `null`; a human typing between the two
  captures is movement and reads as work, which is a narrow and self-correcting wrong answer.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

