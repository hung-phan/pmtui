---
id: decision-208
title: 2026-12-21 — a receipt records the socket its child runs on
date: '2027-01-02T10:57:54Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `ReceiptSession` carries a `socket`, and the job harvest probes THAT server when it
  is not this dashboard's. `Driver` gained a defaulted `socket()` accessor so a caller holding
  `&dyn Driver` can record it; `App` gained an injected `DriverForSocket` factory, on the same
  pattern as `SpawnBroker::now_ms`, so a test needs no second tmux server.
- **Why the socket and not a pid** — a tmux server OUTLIVES the dashboard that started it, and the
  broker lease is handed over when its holder exits, so the next holder asks its own socket about a
  child still running on the previous one. `has-session` there exits non-zero and
  `TmuxDriver::is_alive` is `Ok(status.success())`, so the child reads as dead with no error to
  catch. The socket is the only thing that answers the real question — "which server do I ask?" —
  and it makes the handover case WORK rather than merely be skipped.
  → the entry below, for the pid guard that was measured and rejected.
- **CONSULTED ONLY AFTER OUR OWN PROBE SAYS DEAD** — a session that answers alive IS on this socket,
  so the recorded one can change the answer in one direction only. A review measured the cost of the
  eager shape on the previous attempt: a per-row read on every 500 ms frame, on the UI thread, where
  the identical probe's existing use in the same file is rate-limited to 30 s and sits behind two
  cheap short-circuits.
- **An unreachable child is LEFT, not answered and not stranded** — the cancel arm returns with a
  once-only log line naming the row, and the cancel marker stays pending for the dashboard that can
  reach it. Answering it would write `cancelled` over a running job, and a job is answered once, so
  the result that job goes on to write would be discarded.
- **Compatibility** — the field is `#[serde(default)]`, and an EMPTY socket means "this socket",
  which is exactly the behaviour before the field existed. So a receipt written by an older build
  keeps working, and `a_receipt_with_no_socket_is_judged_on_this_dashboards_own_probe` pins it.
- **Consequence** — the lease is still keyed on the registry alone, so the role still hands over;
  this makes the handover safe rather than preventing it. `state::SessionInfo.socket` is still dead
  code, now with a live sibling that does the same job for a child.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

