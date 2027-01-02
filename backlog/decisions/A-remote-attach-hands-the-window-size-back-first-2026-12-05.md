---
id: decision-102
title: A remote attach hands the window size back first (2026-12-05)
date: '2027-01-02T10:55:51Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `RemoteHost::attach_argv` runs `tmux set-option -t <session> window-size latest`
  before `attach-session`, as one ssh invocation with an unquoted `;` between two
  individually-quoted commands.
- **Evidence** — that host's own pmtui fits the agent's window to its preview with
  `resize-window`, which flips tmux to `window-size manual` and LEAVES it there. Measured on the
  real devbox: the window was 100x150 with `window-size=manual` while the attaching client was
  160x45, so the composer sat about a hundred rows below the screen and the human could neither
  see nor control what they typed. After the fix, 150x41 and `window-size=latest`, composer
  visible. This is the invariant `AGENTS.md` already stated for every LOCAL attach path; the
  remote one was written without it.
- **Rejected** — resizing from the dashboard before queueing the attach: the size wanted is the
  size of the terminal the human is about to be in, which only the far tmux learns when the client
  arrives. `window-size latest` is tmux answering that for itself.
- **Consequence** — a new remote command that attaches must carry the same prefix. The `;` and the
  `|| true` are the only unquoted shell in that script, and a test pins that.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

