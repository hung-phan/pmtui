---
id: decision-194
title: 2026-12-18 — claude's Interrupt and StopFailure are turn ends
date: '2027-01-02T10:57:37Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the claude `--settings` injection (normal launch and fork) registers `StopFailure`
  beside `Stop`, and `Interrupt` too when the `claude` on `PATH` is 2.1.335 or later. All of them
  append the same turn-end byte `.` to `turn-complete`, so the file still means one byte per turn
  end and every reader is unchanged. The version comes from `claude --version`, probed once per
  process with a 3s bound (`installed_claude_supports_interrupt` in `src/worker/launch.rs`); a
  failed, slow or unparseable probe omits `Interrupt`, which is the old behaviour. Under cargo
  (`CARGO_MANIFEST_DIR` set) the probe is skipped, so no test runs a real claude.
- **Evidence** — claude 2.1.351, live, with TMUX set: `Interrupt` fired once per Esc (3/3), and no
  `Stop` followed it. An Esc therefore left the nudged turn looking unfinished, and
  `turn_in_progress` held an idle pane until the stall backstop. Only Esc was measured. claude's
  documentation says `Interrupt` also covers Ctrl+C, a stop request (reason `stop`) and a
  permission denial (reason `permission_denied`). claude 2.1.300, which predates `Interrupt`, shows
  an interactive "Settings Warning … Unknown hook event "Interrupt" was ignored" dialog at EVERY
  launch when it is registered (in `-p` mode it prints the warning and `Stop` still fires), hence
  the version gate. 2.1.300 accepts `StopFailure`. `StopFailure` is documented as the end of a turn
  an API error stops; it could not be triggered on 2.1.351, so it is not live-verified. This build
  prints `claude 2.1.351.2007 (ASBX Claude Code, channel stable)`, so the parser takes the first
  token that starts with a digit.
- **Rejected** — `UserPromptSubmit` start records that hold a nudge until an end. A start that
  nothing closes (a host `UserPromptSubmit` hook that blocks the prompt, a Ctrl+Enter queued send,
  claude exiting mid-turn, possibly a slash command) holds an idle pane until a false `Stuck`.
  Before this, with no baseline after a monitoring report, that pane fell to the screen gate.
  Holding on a `Stop` whose `background_tasks` is non-empty, until claude's own wake turn ends: an
  agent that starts a long-lived background task (a server, a watcher, a long build) and writes a
  monitoring marker would get a false `Stuck` at the 1800s backstop instead of its scheduled
  nudge. Both holds buy little: pmd nudges on the agent's own schedule, and claude queues text
  typed mid-turn. Registering `Interrupt` unconditionally: it blocks every launch on an older
  claude. `#{pane_title}` as a busy signal: claude animates it (`◐`/`◑`) only when `TMUX` is not in
  its env, and a pane tmux spawns, which is pmtui's case, shows `✳ <topic>` for the whole turn.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

