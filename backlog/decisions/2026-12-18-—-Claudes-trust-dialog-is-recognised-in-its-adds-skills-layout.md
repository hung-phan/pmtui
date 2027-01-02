---
id: decision-179
title: 2026-12-18 — Claude's trust dialog is recognised in its "adds skills" layout
date: '2027-01-02T10:57:19Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `classify_claude_trust_dialog` finds the "Security guide" anchor anywhere in the
  rows between the question and the options, read as one text, not only as a row of its own; a
  narrow pane that wraps the phrase still matches (found by review). Every other anchor (the question, two adjacent
  options, the Enter/Esc footer, compared case-insensitively) is unchanged.
- **Why** — found by running a real Autopilot conductor in a fresh folder: newer Claude, for a
  folder that adds skills (every folder pmtui launches in, because it installs its own), draws the
  link at the end of "Files here can run code and change settings without asking. Security guide".
  The dialog went unrecognised, the pane read Busy, and pmd recorded `held: busy` on every wake: the
  row said "monitoring · working" and the header counted it running, for 30 minutes, until the
  stall backstop would have escalated a misleading "wedged, no progress". With the fix the same pane
  becomes "needs you — waiting on an interactive prompt… answer it there" within one sweep.
- **Not changed** — the dialog is `HumanOnly` and is never answered by pmd or a decider
  (`docs/DESIGN.md`, trust boundaries).

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

