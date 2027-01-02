---
id: decision-23
title: A restart's exit family comes from the outcome, not from the call
date: '2027-01-02T10:54:27Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `Restarted::outcome` maps a finished restart to the 0/3/1 families: a pane that
  could not be ended, or a relaunch that failed, is NOT `done`. A contended per-session
  `driver.lock` is the 3 family. `session_ops::restart` also refuses BEFORE touching the pane when
  nothing would relaunch the row: a driven row that is paused (pmd reconciles enabled rows only),
  or one whose host has no pmd holding `lease::daemon_lock_path`.
- **Evidence** — the review found `--restart` answering exit 0 with `changed: true` while the pane
  was dead and nothing was running: `Restarted.done` was hard-coded `Done::Changed`, so a
  `NotStarted` launch, a failed `terminate` and a lost `driver.lock` race all reported success. And
  the driven arm wrote a `wake_generation` bump without asking whether any pmd would read it — on a
  host with no pmd (pmd is optional, and the remote listing works without one) `r` killed the agent
  and said "pmd was woken to start it". The refusal this branch deleted ("`r` needs a `Pmd` there")
  was right about that one case.
- **Rejected** — starting a pmd from the CLI to make the driven arm work. Starting a daemon on
  another machine is a bigger act than the verb promises; the dashboard does it locally through
  `ensure_daemon` because a human pressed a key there. Also rejected: returning the failure as a
  `Refusal` from `restart` itself — the pane is already gone by then, and the caller must still be
  able to say so.
- **Consequence** — a script may branch on `--restart`'s code again: 0 means an agent is running,
  3 means ask again, 1 means it is not coming back by itself. A test holds every arm of
  `outcome` and both pane-untouched refusals.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

