---
id: decision-27
title: '`r` is delegated, and the launch it needs became a free function'
date: '2027-01-02T10:54:31Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `pmtui session --restart` exists, and the dashboard's `r` on a remote row is
  delegated to it. `session_ops::restart` is the ONE implementation: it refuses an unstartable row,
  proves a live codex conversation, ends the pane, clears the chat lock, and then either wakes pmd
  (for a row pmd drives, because that launch is pmd's) or launches the agent itself. The launch
  moved out of `App` into `src/bin/pmtui/launch.rs` (`start_undriven`, `seed_conversation_id`,
  `effective_conversation_id`) so a CLI with no dashboard runs exactly what `n`, `Enter` and `r`
  run.
- **Evidence** — the human asked for `r` and `f` on a remote row rather than the refusals. The
  obstacle `AGENTS.md` recorded ("restart and fork need a `Pmd` or the spawn broker, and a core
  taking six injected dependencies is the App method with extra steps") turned out to be four
  values, not six: a driver, a `ManagedEnv`, `claude_home` and a registry path — all of which a
  CLI builds from `--registry` and `--socket`. Two of the three paths need no pmd at all: a driven
  row's relaunch is a `control.json` wake, and an undriven row's is the shared launch.
  `tests/integration/session_restart.rs` proves it against real tmux — two restarts, the pane's pid
  changes, and both launches carry the SAME conversation id — and fails when the launch is skipped.
- **Rejected** — cycling pmd from the CLI the way the dashboard's `r` does. The dashboard stops pmd
  so it cannot nudge a dying pane; a CLI stopping another machine's daemon to restart one row is a
  far bigger act than the verb promises, and pmd's own next sweep is what relaunches a driven row
  anyway. Also rejected: a `wait_pane_gone` guard after `terminate`. I added one on the theory that
  `kill-session` returns before the session is destroyed and the relaunch would read `AlreadyAlive`
  — then traced it and found `terminate=Ok` with `is_alive=false` immediately. The failure was my
  test restarting before the first engine had written its argv. A guard with no measurement behind
  it is exactly what this file exists to prevent, so it went.
- **Consequence** — `launch.rs` is now the one place a session is started outside pmd. A second
  copy of it would mean a remote restart that mints a conversation where the local one resumes.
  `r` no longer appears in the refusal lists.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

