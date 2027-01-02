---
id: decision-236
title: 2026-12-23 — a turn-end signal is advisory on codex
date: '2027-01-02T10:58:28Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
`pmd doctor` ran `inspect_turn_signal` on every row and warned when the signal lagged. On codex it
warned on rows that cannot do better: codex reports a turn end through its `notify` hook, and
pmtui's own hook is the only thing that writes `turn-complete`.

**Evidence.** The laptop ran five real codex sessions (codex `0.179.0.1081`, pmtui at `11667c3`),
each a fresh Standard session on its own socket and scratch registry. 0 of 5 missed: every run
wrote a `conversation-id` that matched the thread id of that run's newest rollout file, and
`turn-complete` was 1 byte in all five. So a codex row's turn signal is not unreliable on a fresh
first turn — but it is also not pmd's to repair, because the engine is the authority
(`docs/DESIGN.md`, "Codex identity").

**Chosen.** `inspect_turn_signal` takes the expected `Engine` and returns a PASS on
`Engine::Codex`, carrying BOTH counts and distinguishing an absent signal from an unreadable one:
"turn-end signal is advisory on codex (1 fired, 40 reports)", "(none yet, 7 reports)", or
"(unreadable: …, N reports)". What goes away is the warning that asks the human to act; the numbers
stay.

**A PASS THAT DROPS THE DENOMINATOR HAS THROWN THE EVIDENCE AWAY.** The first cut printed the byte
count alone through `unwrap_or(0)`, and `pmtui-codex` showed what that costs: 1-of-40 and 1-of-1
read identically, and a metadata error read as "never fired". The byte still matters on codex even
though the scheduler disregards it — the Monitoring view consumes it (`view/agent_loop.rs:202`) and
the same `notify` writes the resume identity (`worker/launch.rs:714`). A missing identity is checked
at ITS OWN sink, never inferred from a missing byte here.

**The 0/5 is narrower than it looks.** It measures FRESH FIRST TURNS. Resumed sessions, long turns
and tool-using turns, and Autopilot under pmd are not covered by it.

**Also measured, and not acted on.** Option 3 of codex's "Hooks need review" dialog is labelled
"hooks won't run" and does NOT stop pmtui's notify hook — only the user's and plugin hooks are
skipped. That dialog returns on EVERY codex launch, so an unattended Autopilot codex launch waits
behind it until a human answers. pmd escalates it (v0.3.32), so the human is told. Answering it
automatically is NOT taken: it is a trust decision, and auto-approving codex trust is forbidden
(`docs/DESIGN.md`, "Trust boundaries").

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

