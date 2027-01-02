---
id: decision-132
title: Pane input holds one lock; only codex needs a submit proof
date: '2027-01-02T10:56:25Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — every pmd or pmtui pane input owns `input.lock` across the final pane recheck,
  the paste and Enter. ON CODEX ONLY, a second Enter is sent and the composer is read back as
  proof. A failed proof is exit 1, keyed on `tmux::SUBMIT_UNPROVEN` (`src/tmux/real.rs`, re-
  exported at `src/tmux/mod.rs:48`), never 3.
- **Evidence** — claude 2.1.316 submits on ONE Enter, checked through a real pane three ways: a
  70-byte multiline paste, a 996-byte paste, and a paste with no gap before the Enter (a race
  test — the driver waits only 100–200 ms). Each was confirmed by the turn starting and the
  cost counter moving. Codex's first Enter confirms the paste, so a second is needed.
- **Rejected** — a claude recheck arm, built from reading the code rather than from a pane. It
  was reverted: it bought a 300 ms guard per nudge INSIDE the lock plus a predicate that can
  fail a send which actually landed. Do not re-add it without a capture of claude stranding
  text in its box. Also rejected: classifying a failed proof as retryable — the bytes are in
  the box and only a person can clear them, so 3 ("ask again under the SAME arguments") is a
  loop with no exit. This is the ONE write failure in the 1 family; every other refusal from
  the write path is transient by construction.
- **Consequence** — `pmtui message` and the driver both key their classification on the const
  the bail is built from, so a reword cannot quietly turn it back into a 3.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

