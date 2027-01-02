---
id: decision-212
title: 2026-12-21 — a server that did not answer has not said no
date: '2027-01-02T10:57:59Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `Driver::liveness` answers `Running`, `Gone` or `Unasked`. `Gone` means A SERVER
  ANSWERED and the session is not there, and it is the only answer a caller may delete, retire or
  finalize anything on. `Unasked` means nothing replied, which is proof of nothing.
- **Why `is_alive` could not carry it** — `has-session` exits non-zero for a session a live server
  does not have AND for a socket no server is on, and the exit code cannot tell them apart. The
  wording can. MEASURED against real servers rather than reasoned from the source, because the
  wording is tmux's to change: present → exit 0; live server without it → `can't find session: X`;
  socket with no server → `error connecting to <path> (No such file or directory)`; socket path that
  is a plain file → `no server running on <path>`. Only the second comes from a server that looked.
  `liveness_separates_a_servers_no_from_no_server_at_all` pins all three against real tmux.
- **ADDITIVE, and that was a correction** — the backlog row called this a `Driver` contract change
  and I called it "the smallest and most mechanical" of three. It is neither: `is_alive` has about
  thirty callers, and redefining it would make "no server yet at startup" read as UNKNOWN on every
  ordinary offline row. So `liveness` is a new method defaulted onto `is_alive`, no existing driver
  or fake changed, and only the three readers that act destructively moved onto it.
- **The three readers, and what they stood in for** — the orphan sweep writing a FINAL
  `ended_without_result` for a rowless receipt, the harvest's retirement probe (which answers the
  parent and deletes the session's state), and the cancel. All three carried `unwrap_or(true)`,
  described as "a probe that FAILED counts as alive" — the right direction for the wrong reason,
  because a socket with no server never failed. It exited 1 like any ordinary absence.
- **A JOB'S OWN EVIDENCE OUTRANKS ITS TERMINAL** — the first version of this said only a server's
  `Gone` may retire a row, and that STRANDS THE COMMON CASE: the default tmux server exits with its
  last pane, so an ordinary completed job leaves nothing to answer about it. Measured over a real
  handover — six seconds after a clean exit the parent receipt still read `ready` while the job's
  own done-signal held `0` beside its log. So silence WITH a done-signal or a result retires the
  row, and silence with neither defers. Retirement kills no terminal, so neither path can destroy a
  pane.
- **WORDING IS NOT EVIDENCE; A SUCCESSFUL LISTING IS** — the first classifier read `can't find
  session` as proof of absence, and that is wrong on the SAME tmux version: a live but empty server
  (`exit-empty off`, last session killed) answers `no current target` instead, and the real-tmux
  test passed only because it kept a sibling session alive. Reproduced on 3.6a. `has-session` is
  now only the cheap positive; a successful `list-sessions` is what makes an absence authoritative,
  so no diagnostic text is interpreted at all — which also avoids reading an interpolated socket
  PATH as a server's verdict.
- **The default maps `false` to `Unasked`, not `Gone`** — a two-valued `false` already means both
  "a server said no" and "I could not observe", so a default that promoted it would make every
  future `Driver` authoritative by accident. A driver that can prove absence overrides it. The fake
  needed an explicit `unanswered` arm before any of this could be tested at all.
- **Still open, and recorded rather than half-fixed** — `terminate` counts "no server running" as
  success, which its idempotence contract requires and which a destructive caller cannot tell from
  a kill that landed; and three more readers collapse silence without answering a parent or
  deleting state. → `docs/review-backlog.md`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

