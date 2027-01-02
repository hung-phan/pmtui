---
id: decision-29
title: >-
  A remote pane's liveness comes from the capture's exit code, never from the
  listing's `live`
date: '2027-01-02T10:54:33Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — what an empty remote preview says is chosen by `RemoteFleet::pane_gone`, which
  reads the exit code of the `capture-pane` the preview already runs: `0` is text, `255` or a
  signal is an unreachable host, and any other code is the far tmux answering "no such session".
  The listing's `SessionSummary::live` is NOT read for this. An enabled row whose pane is gone is
  told its host has not started it; only a PAUSED one is told to press Enter.
- **Evidence** — `message_cli::run_list` takes its driver from `$TMUX`, so `live` is computed only
  when the lister has a pane of its own. `RemoteHost::list_argv` runs through `batch()`: a
  non-interactive `ssh host -- pmtui message --list --json`, which has no `$TMUX`. Measured
  against the real dev desktop: ten rows, every one `live: false`, including `prototypes` whose
  pane was visibly rendering its transcript in the dashboard at that moment. The first version of
  this fix read `live` and so told every running remote session it was not running; its two tests
  passed only because the fixture hand-wrote `"live":true`, a value real ssh output cannot emit.
  An independent review caught it, and the measurement above is what settled it.
  The Enter advice was wrong for the same arm: `app::enter` delegates `--resume` only when
  `!v.enabled`, so an enabled row's Enter attaches — to a session that is not there.
- **Rejected** — passing `--socket` to the far `message --list` so it could answer truthfully: a
  host running an older pmtui would reject the unknown flag, and the whole listing — every row from
  that host — would vanish rather than one field being wrong. Also rejected: one
  `has_session_argv` probe per row per poll, which is N ssh round trips every two seconds for a
  fact the capture already carries.
- **Consequence** — `live` stays in the published summary (it is truthful for a reader inside
  tmux) with that limit in its doc comment. Nothing else in the remote path may read it. A future
  "is it live" need over ssh must come from a command whose exit code answers, not from a field.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

