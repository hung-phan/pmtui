---
id: decision-151
title: 2026-12-10 — a READ over ssh has a deadline; a WRITE does not
date: '2027-01-02T10:56:47Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `fleet::run_within` takes a deadline. These get `READ_DEADLINE` (30s): every
  fleet read (listing, panes, capture, outbox), the ack, and the two delegated reads
  (`run_delegated_read`: `--audit` and `--complete-dir`). The read runs on a thread, and past the
  deadline the caller gets `Err`. The late ssh is NOT killed: it is reaped by its own thread, and
  `fleet::OVERDUE` refuses the same argv until it ends. A delegated write (`run_delegated`) keeps
  no deadline.
- **Why** — the review backlog's "the size bound closed one axis of two". A far command that is
  connected and silent wedged its caller for good. `ConnectTimeout` covers setup and the
  keepalives cover a half-open channel, but neither sees a live far process blocked in a hung
  mount. A wedged poll thread froze that host's rows `stale` for the life of the dashboard, and
  stopped its outbox collection and its push channel.
- **The two questions that entry required answered**
  - Killing safely: nothing is killed on the deadline, and the late `Child` is waited on by the
    thread that owns it, so no pid is ever acted on after it could be reused.
  - What a timeout means: it is an `Err`, which every caller already maps to "could not be
    asked". `Capture::Unreachable` changes no answer, so `pane_gone` is not fed silence, and a
    listing `Err` keeps the host's rows (in the poll and in `message_cli`'s cross-host send). A
    failed outbox read clears only the replies collected from it, which the far outbox still
    holds.
- **Rejected**
  - KILLING the late ssh, which the first cut did. Review found that it piles up. A kill ends
    only the local mux client. The far command lives on, and sshd keeps its session, so a retry
    every poll added one stuck far session per 30s until that host's `MaxSessions` (10 by
    default) locked out every form, attach included. That was reasoned from sshd's session code,
    not measured on a real host. The refusal keeps it to one stuck far process per KEY. The key
    is the argv, except that a host's acks share ONE: each ack carries its own token, and a
    per-argv key let one poll leave 16 stuck far `--ack` sessions behind a hung outbox (found by
    the second review). A capture (per session) and a completion (per text) can each still leave
    one per key, which is no worse than before.
  - A deadline on writes: the far write may complete anyway, and "could not reach" for a write
    that happened invites the human to repeat it (a second `--create`).
  - Less than 30s: a listing classifies every far pane, and a slow host must not flicker into
    errors.
- **Consequence**
  - A host stuck in one read shows `still waiting on the last answer` until that far command
    ends. Its rows are kept.
  - `--audit` runs on the UI thread, so a hung one now freezes the dashboard for 30s rather than
    forever, and a second `v` returns at once.
  - One poll iteration can still take up to listing + panes + outbox + 16 acks, each up to 30s,
    before the rows refresh.
  - The far completion's abandoned-ssh shortcut is gone.
- **Supersedes** — the earlier entries that point at the review-backlog row "the size bound closed
  one axis of two"; that row is deleted.
- **Evidence**
  - `a_late_read_is_not_waited_on_and_not_asked_again_until_it_ends` fails with the refusal
    removed. With the deadline ignored, the first cut's test waited the stub's full 30s.
  - Real binary against a stub host whose listing hung for 45s: one stuck process, the bar said
    `devbox ssh: still waiting on the last answer`, the rows were kept, and the host recovered when
    it ended.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

