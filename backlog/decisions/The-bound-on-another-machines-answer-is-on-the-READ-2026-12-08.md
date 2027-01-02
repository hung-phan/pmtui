---
id: decision-107
title: The bound on another machine's answer is on the READ (2026-12-08)
date: '2027-01-02T10:55:57Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — every one-shot ssh command in `src/remote/fleet.rs` goes through
  `run_bounded`, which spawns the child and reads at most N bytes of its stdout instead of
  calling `Command::output()`. Over the bound is `Err`, which each caller maps onto the "could
  not be asked" it already had: the listing keeps the host's rows, the pane set answers `None`,
  the capture answers `Unreachable`, the outbox collects nothing. The child is KILLED, not
  waited on.
- **Evidence** — `output()` reads until EOF, so the size of the answer was the far side's to
  choose. The per-answer length tests that followed it — `out.stdout.len() >
  OUTBOX_ANSWER_MAX`, whose own doc claimed "a planted directory cannot be read into memory in
  full" — ran once the whole document was already on this heap, so they bounded the serde parse
  and nothing else. Five commands took that shape: the listing, the pane set, the capture, the
  ack and the outbox. The outbox is the one with a named attacker (a planted file never goes
  through `write_outbox_reply`, so `OUTBOX_MAX_ENTRIES` does not apply to it), but all five read
  bytes another machine chose.
  `an_oversized_outbox_answer_is_not_read_to_the_end` is the measurement: the stub writes past
  the bound and then blocks for ever, and the old code waited **30.3s** for an EOF that was not
  coming — a poll thread wedged for as long as the far side cares to hold the pipe. The test
  asserts the elapsed time so that is a FAILURE rather than a hang.
- **Rejected** — bounding only the outbox, which is the row the review raised. The other four
  are the same defect with a less obvious attacker, and leaving them would put "a guard exists
  here" next to four sites where it does not. Review then found three MORE outside `fleet.rs`
  (`app/remote_ops.rs`), and the worst-placed instance of the defect was among them: `--audit` is
  fetched ON THE KEYPRESS, so an unbounded read there lets the far side choose how much of the UI
  THREAD's heap to take — the dashboard stops, not one host's rows. They share the bound through
  `run_delegated`.
- **IT BOUNDS SIZE, NOT TIME, and this entry said otherwise.** `read_to_end` over a `Take` returns
  at EOF *or* at the limit, so a far side that writes UNDER the bound and holds the pipe open
  wedges the caller exactly as `output()` did — measured at 8.25s on a stub that prints one line
  and sleeps. The 30.3s measurement below is of an OVER-bound answer, which is the only case this
  closes. The wedge is older than this change and is NOT fixed here; `batch()` carries
  `ConnectTimeout` but no `ServerAliveInterval` (only `serve_argv` has one), so a half-open channel
  is not torn down either. See `docs/review-backlog.md`.
- **Rejected** — a deadline, for now. A watchdog that kills by pid cannot distinguish a reaped
  child from a reused pid, which is the one thing the worker protocol forbids outright, and a
  non-blocking read loop is a design with its own question (what does a timeout MEAN to
  `pane_gone`?). It deserves its own entry and its own evidence.
- **Consequence** — the OUTBOX bound is a denial surface, which this entry has to say: a planted
  set of files totalling more than `OUTBOX_ANSWER_MAX` (~704 KiB) blocks every legitimate reply
  from that host for as long as it sits there, silently, because the `Err` is discarded and no ack
  is ever queued to clear it. That is unchanged from the old post-`output()` length test, and it is
  the price of refusing rather than truncating.
- **Rejected** — truncating to the bound instead of refusing. Every caller reads a SHORT answer
  as a fact: a pane set missing a name says that session's pane is gone, which blanks a live
  preview, and that is the failure this module has already shipped twice.
- **Consequence** — `run_bounded` sets `stdin` to null, which `output()` did implicitly and
  `spawn()` does not — an ssh that inherited the dashboard's stdin would read the human's
  keystrokes. One bound, `SSH_ANSWER_MAX` (4 MiB), covers the commands whose honest size is "a
  screen or a listing"; the outbox keeps `OUTBOX_ANSWER_MAX`, derived from what a legitimate
  outbox can hold.
- **ONLY THE LISTING CAPTURES STDERR**, and that is a correctness choice rather than a saving.
  A captured pipe needs a reader thread, and that thread can only end at EOF — which is not ours
  to guarantee: `kill` reaches the DIRECT child only, so a backgrounded descendant holds the write
  end and a `join` waits for as long as it lives. Review measured 20.2s. Everything except the
  listing now runs with `Stdio::null()`, so there is no pipe, no thread and nothing to join; the
  listing's reader hands its bytes over a channel read with a 500ms bound.
- **AND THAT READER KEEPS THE TAIL, NOT THE HEAD** (`spawn_stderr_tail`). `short_error` shows the
  LAST non-empty line, because ssh's first lines are a banner rather than the reason — so a
  `take(STDERR_MAX)` kept exactly the wrong end, and past the bound the host row showed a partial
  line from the middle of the stream with ssh's real reason discarded. Review measured a row
  reading `noisy-banner-lin`. It is the same end-keeping rule the audit reader follows
  (`keep_newest`, never `truncate`). It also reads to EOF rather than stopping at the bound,
  because stopping closed the pipe and SIGPIPE'd a chatty-but-working far side mid-answer, losing
  the document it was printing.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

