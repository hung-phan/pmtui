---
id: decision-149
title: 2026-12-10 — `n` on another host completes the folder from that host
date: '2027-01-02T10:56:44Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the create form's Directory row, aimed at a far host, asks that host's
  `pmtui session --complete-dir <text>` and draws its `DirCompletion`. The ask runs on a thread
  (`App::tend_far_dir_completion`, from `finish_frame`), with ONE in flight. An answer is taken
  only for the host and text it was asked for, and a keystroke drops the old answer at once.
- **Why** — the human: "when i try to use n to create new session on devbox, i don't see
  autocompletion for path". #117 switched completion off for a far host, because this machine's
  disk says nothing about that one.
- **Rejected** — a raw `ls`/`find` over ssh: it would be a second copy of the completion rules
  (dotfiles, symlinked roots, the `/` tail, `~`) that could drift from `path_complete`. Asking on
  the keystroke: a cold ssh is 1.86s, and the frame must not wait for it. One ask per key: fast
  typing would queue an ssh per character, so a stale answer is dropped and the newest text is
  asked next.
- **Consequence** — a failed ask, or a far build without the verb (exit 2), settles that text as
  "no completion", so an unreachable host is asked once per text and not once per frame. An ask
  older than `FAR_ASK_MAX` (10s) settles its text the same way. Without that limit, a far
  `read_dir` on a hung mount held the only slot for good, and completion stopped for every host
  until the dashboard restarted (found by review). The timed-out ssh is abandoned, not killed,
  until `run_bounded` gains a time bound (`docs/review-backlog.md`).
- **Evidence** — `tests/far_dir_complete.rs` (11 tests) and two `session_cli` tests. The real binary
  ran against a stub-ssh second fleet: `pro` listed the far `projects/` and `prose/`, `proj` drew
  the ghost, and `→` descended into the far `projects/`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

