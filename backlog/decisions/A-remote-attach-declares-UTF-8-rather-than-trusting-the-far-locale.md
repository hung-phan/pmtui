---
id: decision-92
title: A remote attach declares UTF-8 rather than trusting the far locale
date: '2027-01-02T10:55:40Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `attach_argv` passes tmux's `-u`, before the subcommand.
- **The bug the human reported** — "when I enter the remote session, the icon or glyphs doesn't
  display correctly. It displays `__` instead."
- **Cause** — `ssh host -- cmd` runs a NON-LOGIN shell. A host that exports `LANG` from its login
  profile therefore hands tmux nothing: on the devbox, `locale charmap` is `ANSI_X3.4-1968` and
  `LANG`/`LC_ALL`/`LC_CTYPE` are all empty over `ssh … --`, while `zsh -l -c 'echo $LANG'` answers
  `C.UTF-8`. The client does send them (`ssh -G` shows `sendenv LANG`), but that sshd has no
  `AcceptEnv`, so `SendEnv` is a no-op. tmux decides UTF-8 ONCE at startup from `LC_ALL`/`LC_CTYPE`/
  `LANG` (or `$TMUX` being set), so `CLIENT_UTF8` stays unset and `tty_check_codeset` runs its
  underscore path: `new.data.size = gc->data.width; memset(new.data.data, '_', new.data.size)` —
  ONE UNDERSCORE PER COLUMN, so a width-2 glyph arrives as exactly `__`. Box drawing degrades to
  DEC ACS (`lqqqk`) instead, which is why the report named icons rather than everything.
- **Why only pmtui's attach** — a hand-typed `ssh devbox` then `tmux attach` gets a LOGIN shell and
  its `C.UTF-8`, so glyphs are fine. That asymmetry is what identified the non-login shell.
- **Evidence** — reproduced with no ssh at all, two tmux clients on scratch sockets against one
  glyph pane, `TMUX` unset (load-bearing: with `$TMUX` set tmux assumes UTF-8 and the repro
  passes with the fix reverted):

      no locale, no -u          no locale, with -u
      lqqqqqqqk                 ┌───────┐
      x _ _ _ _ x               │ ◐ ○ ● ✻ │
      __ auto  _ warn  _ ok     ⏵⏵ auto  ⚠ warn  ✓ ok

- **NOT `capture_argv`** — `capture-pane -p` writes grid bytes to stdout and never reaches
  `tty_check_codeset`, so the PREVIEW was always correct over the same ASCII-locale ssh. That is
  the one fact that separates this from a far-side encoding problem.
- **NOT the local attach** — `TmuxDriver::attach_command` inherits pmtui's own environment, which
  is UTF-8 or the ratatui dashboard would be unreadable before any attach. A second `-u` would be
  another place to keep true for no measured defect.
- **Rejected: forwarding the locale** (`SendEnv`, or prefixing `LANG=…` into the remote command).
  `SendEnv` is a no-op against an sshd with no `AcceptEnv`, and hard-coding a locale name guesses
  at what exists on the far host. `-u` needs nothing from the far side.
- **Residual risk** — `-u` forces UTF-8 output on a terminal whose locale denies it. The only
  terminal it reaches is the one already drawing `┌ ◐ ✻` for the dashboard, so a client it would
  hurt cannot have got this far.
- **Consequence** — the test asserts `'-u' 'attach-session'` as a PAIR. `-u` is a tmux global flag
  and tmux rejects it after the subcommand, and a bare `contains("-u")` also matches the
  `set-option` half of the script, so it would pass with the flag in a place that does not work.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

