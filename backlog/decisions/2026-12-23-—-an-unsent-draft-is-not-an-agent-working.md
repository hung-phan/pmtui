---
id: decision-231
title: 2026-12-23 — an unsent draft is not an agent working
date: '2027-01-02T10:58:22Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `HoldReason::Draft` ("your unsent draft") is reported when a non-idle pane is idle but
holds the human's own text. `busy_pane_recheck` takes the reason as a parameter, and `nudge` keeps
the styled capture it was already taking instead of discarding it through `styled_activity`.

**Evidence.** `send_gate.rs:106` maps `Idle + claude_draft_in_box` to `PaneActivity::Busy` — correct
for the SEND GATE, which must not type over a draft — and the feed then rendered that through
`HoldReason::Busy`, whose label is "agent working". So a session doing nothing, holding text its
human had not sent, was reported to that human as a working agent.

**THREE SITES, NOT ONE, AND A DIALOG IS NOT A DRAFT — both found by `pmtui-codex` after the first
cut.** `drive.rs:326` and `stops.rs:413` hardcoded `Busy` ahead of the nudge path, so the first
version reached only one of the three places a hold is written; my own new test failing with
`Held(Busy)` was the proof. All three now call one `styled_hold`, which captures the styled frame
once and diagnoses it there.

`styled_hold` orders DIALOG FIRST, the way `classify_pane_styled` already does. `pmtui-codex` linked
the branch library and fed it a boxed dialog drawn in ordinary foreground rather than dim:
`dialog=true, send=Busy, executing=false, draft=true` — exactly the triple that yielded `Draft`, so a
dialog visible at the final nudge recheck, or when `stops` retries an answer, displayed "your unsent
draft". Typing stayed blocked, so it was a wrong LABEL and not a wrong action.

**And `Draft` requires NOT EXECUTING**, because a streaming Claude with queued text also satisfies
`claude_draft_in_box` — the exact mirror of this bug, and the fix would have introduced it.

**`tmux::styled_activity` IS GONE.** Discarding the styled frame was its only job, and that is what
made every non-idle hold call itself `Busy`. Coverage found it: once all three sites moved to
`styled_hold` it had no callers, and `send_gate.rs` fell below the per-file function bar.

**Two of this entry's tests first passed VACUOUSLY, and both were caught by mutation rather than by
reading.** The scheduler-level dialog test asserted "not `Draft`" on a path where `park_dialog` runs
first, so the tick Escalates and no hold exists to be wrong about; it now exercises `styled_hold`
directly, with inline assertions that the fixture really is both a dialog AND a draft match. A
negative assertion about a record that may not exist proves nothing.

**The two warnings at `nudge.rs:145` are respected, and they are why this is the shape it is.** The
captures are NOT reordered: the plain one still comes first, and it is still the only thing
fingerprinted, because `pane_progress_recheck` compares that against later plain captures and a
spurious difference reads as progress and resets the stall clock. The styled text is only READ, for
the draft predicate. A styled-capture error still classifies `Busy`, exactly as `styled_activity`
did.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

