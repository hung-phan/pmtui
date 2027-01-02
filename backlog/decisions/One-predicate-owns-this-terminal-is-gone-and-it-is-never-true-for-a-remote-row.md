---
id: decision-20
title: >-
  One predicate owns "this terminal is gone", and it is never true for a remote
  row
date: '2027-01-02T10:54:24Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `render::terminal_known_gone(v)` is `v.host.is_none() && !v.session_live`, and the
  four places that judged a row by its liveness flag now go through it: `row_offline`, the Task
  card's OFFLINE cue, the Standard row's running-vs-idle bucket, and `fork_refusal`'s "still
  working" gate. A remote row's terminal is UNKNOWN, never known-gone.
- **Evidence** — the user reported it on their own fleet: "prototypes report wrong status while
  prototypes is still running fine … it mentions terminal offline". The devbox reported
  `enabled: true, tier: autopilot, state: monitoring, working: true` — and `live: false`, because
  the far `message --list` computes `live` from `$TMUX` and an ssh command has none. `row_offline`
  read that flag, so every working remote session landed under PAUSED / OFFLINE wearing the offline
  cue. This is the SECOND bug from the same false flag (the first declared a running session's
  preview dead), and both were hidden by one test fixture that hand-wrote `"live":true`, which no
  real host can emit — that fixture now carries `false`, like the wire.
- **Rejected** — setting `session_live: true` for a remote row in `remote::view`: it would read as
  "the pane is up", which is a lie in the other direction, and a genuinely dead far pane would
  then look alive. Also rejected again: making the far side answer truthfully (a `--socket` on
  `message --list` breaks an older host's whole listing) or probing `has-session` per row per poll
  (N round trips every two seconds for a fact the preview's own capture already carries).
- **Consequence** — AGENTS.md's rule "NEVER read the listing's `live`" now has one enforcement
  point instead of four honour-system call sites. A new reader of `session_live` must go through
  `terminal_known_gone` or state why it is exempt. Verified on the real fleet: `prototypes` sits
  under AUTOPILOT as `monitoring [A] @devbox` with its live transcript, and the nine genuinely
  paused rows stay paused.
- **Also checked, and left as a stated limit** — `attached` is `live && has_clients`, so it is
  false over ssh too: a remote row never shows the attach chip, and `fork_refusal`'s local
  "a human is attached" arm never fires for one. That is an OMISSION, not a false claim, and the
  far host's own gate still refuses a send or a fork into an attached pane — so the cost is one
  wasted round trip, not a wrong action. Recorded on the field itself. `working` and
  `working_confirmed` are fine: `working` is read from the engine's turn-end signal FILE, which
  crosses ssh, and `working_confirmed` already documents itself as false from a one-shot read.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

