---
id: TASK-39
title: 2026-12-07 — A remote attach stops rendering every glyph as underscores
status: Done
assignee: []
created_date: '2027-01-02T11:01:37Z'
labels:
  - journal
dependencies: []
ordinal: 39000
workflow_history:
  - at: '2027-01-02T11:01:38Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `attach_argv` passes tmux's `-u`, before the subcommand
(`src/remote/host.rs`).

**Why** — the human reported that entering a remote session shows `__` where icons belong.
`ssh host -- cmd` runs a non-login shell, and the devbox exports `LANG` only from its login
profile: over `ssh … --` its `locale charmap` is `ANSI_X3.4-1968` and `LANG`/`LC_ALL`/`LC_CTYPE`
are empty, while `zsh -l -c` answers `C.UTF-8`. Its sshd has no `AcceptEnv`, so the client's
`SendEnv LANG` never lands. tmux then leaves `CLIENT_UTF8` unset and `tty_check_codeset` writes one
underscore per column of each glyph — a width-2 glyph becomes literally `__`. A hand-typed
`ssh` + `tmux attach` gets a login shell, which is why only pmtui's attach showed it.

**Evidence** — reproduced with no ssh: two tmux clients on scratch sockets against one glyph pane,
`TMUX` unset. Without `-u`: `__ auto  _ warn  _ ok` and `lqqqk` box drawing. With it:
`⏵⏵ auto  ⚠ warn  ✓ ok`. The preview was never affected — `capture-pane -p` writes grid bytes and
skips that codepath entirely, which is what separated this from a far-side encoding problem.

**Not changed** — `capture_argv` (see above) and the local attach (pmtui's own environment is
UTF-8 or the dashboard would already be unreadable).
<!-- SECTION:FINAL_SUMMARY:END -->
