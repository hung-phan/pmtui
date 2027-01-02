---
id: decision-289
title: >-
  2026-12-30 — an editor setting may carry arguments, and is parsed without a
  shell
date: '2027-01-02T10:59:35Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `editor_argv_for` splits `$VISUAL`/`$EDITOR` with POSIX quoting (`shell-words`), appends
the temp path as ONE literal word, and refuses an unbalanced quote or an empty program with the form
intact. One `spawn_editor` replaces the three hand-offs that each built their own `Command`.

**Evidence:** `EDITOR="code --wait"` and `EDITOR="subl -w"` are ordinary settings and all five
hand-offs — brief, goal, directive, send and the scheduled task — were dead for them, because the
whole variable went to `Command::new` as a program name. Measured by `pmtui-codex` on the real
dashboard: `VISUAL="true --wait"` answered `could not launch editor "true --wait"`.

**Alternative rejected, and it does not even work:** `sh -c '"$EDITOR" "$1"'`. I proposed it as the
dependency-free option, on the strength of git's `GIT_EDITOR`. `pmtui-codex` RAN it with
`EDITOR="true --wait"` and got exit 127, `true --wait: command not found` — a quoted expansion is ONE
argv word, and shell syntax inside an expanded variable is not reparsed. Making it work means
UNQUOTING, which turns a value containing `;` into a command: a far wider contract than supporting
editor arguments, and not what git promises either.

Also rejected: splitting on whitespace, which breaks an unquoted path containing one; and a
metacharacter heuristic choosing between a shell and a direct spawn, which is two execution modes
where one will do.

**Consequence:** the parse prevents text being read as shell syntax. It does NOT protect against
whoever sets the environment choosing which executable runs, and is not meant to — `pmtui-codex`
found no path from `checkpoint.json`, the registry, `pmtui.json`, a remote message or a managed pane
into a running dashboard's `VISUAL`/`EDITOR` (`session.rs` reads its own process environment, and
`ManagedEnv::vars` sets only `PMTUI_*`), while noting that a parent shell, a terminal launch
environment or a wrapper of course chooses the environment for a NEW pmtui.

AN UNQUOTED PATH WITH SPACES IS KEPT WHOLE when it names a real file, because that worked before this
parse existed and a setting that works must keep working. A path that does not exist is still split,
so a typo stays the words the human typed rather than becoming one unlaunchable name. Checked only
when the split produced several words, so the ordinary case stats nothing.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

