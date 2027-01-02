---
id: decision-19
title: '"Not known idle" is not busy, and "not known gone" is not running'
date: '2027-01-02T10:54:23Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — a question about a REMOTE row is answered from what its host SAYS, never from the
  absence of a signal. `fork_refusal` refuses only on `agent_working == Some(true)`;
  `display::status_category` calls a remote Standard row running only on `Some(true)`. A local row
  keeps its own rule byte for byte, because its pane is this machine's to see.
- **Evidence** — the first cut of the offline fix routed both through `terminal_known_gone`, which
  is false for a remote row — so `!terminal_known_gone(..) && working != Some(false)` became
  "refuse unless positively idle". `working` is `None` for every Standard row and every
  non-Monitoring run (`view::read_agent_loop`), so `f` was refused on nearly every remote row with
  "still working; fork once it is idle" — a message no human action clears. Measured on the real
  fleet: a PAUSED remote row said exactly that; after the fix the same keypress delegates and the
  host answers with its own reason, and its failed fork discarded its staged row (the far listing
  still shows ten sessions, no leftovers). The same inversion made every remote Standard row wear
  the running glyph forever, which AGENTS.md forbids by name — and that call site had no bug behind
  it at all: the reported row was on autopilot and never took that arm. An independent review found
  both; I had changed more than the symptom needed.
- **Rejected** — reverting `display.rs` to `!session_live`: that calls a working remote row idle,
  the mirror of the bug being fixed. The host's own signal is the only thing that crosses.
- **Consequence** — four more fixtures that hand-wrote `"live":true` now carry `false`, so no test
  rests on a value the wire cannot emit. Two gaps stay recorded rather than fixed: an UNSELECTED
  remote row with a dead pane still shows its host's last state (only the preview's own capture
  knows, and only for the selected row), and `attached` remains an omission. The reviewer also
  noted `row_offline`'s SPEC sentence was now false for a remote row; `docs/SPEC.md` says so.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

