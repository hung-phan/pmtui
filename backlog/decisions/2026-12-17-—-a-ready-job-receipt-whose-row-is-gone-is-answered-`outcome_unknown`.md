---
id: decision-169
title: >-
  2026-12-17 — a ready job receipt whose row is gone is answered
  `outcome_unknown`
date: '2027-01-02T10:57:07Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — after the harvest, the broker runs an orphan sweep (`answer_orphan_receipts`,
  every 30s) over every receipt in every row's requests directory. A JOB receipt in `ready` is
  rewritten to `outcome_unknown` (code `readiness_unknown`, a message naming the gone row) when ALL
  hold: no registry row has the receipt's `session.id`; the broker holds no job for
  `(parent, request_id)`; the receipt is older than `ORPHAN_GRACE_SECS` (300s); the process its
  `claimed_by` (`pid:<n>`) names is not alive unless it is this one (`kill -0`; the repo takes no
  `libc`); and its `tmux_session` is not alive on this dashboard's socket and has no client, with a failed probe
  counted as alive. Every other field of the receipt is kept.
- **Why** — reported by the devbox session, which found three receipts reading `ready` for 78 days
  with no row: for a job that is the ask-again family, so a coordinator re-asks for ever and
  `spawn --status` calls dead children running. The only writer that could move them was the
  harvest, which iterates ROWS, so a receipt left `ready` once its row is gone has nothing that can
  ever answer it. The review found today's `d` writes `cancelled` before it drops the row, and a
  dead dashboard leaves the row for the next broker, so those receipts most likely came from older
  code or a cancel write that failed; the sweep is the backstop for any such path.
- **Why these tests of liveness** — the hard half is never touching a job that IS alive. A
  receipt carries its tmux session, the same one the harvest asks about, so the sweep asks the same
  question; the grace window covers a row being written and a pane starting; `has_job` covers a
  request the broker is still launching. `Claimed`/`Staged`/`Launching` are left alone: they belong
  to the broker in flight, and its own recovery answers them.
- **Rejected** — deleting the receipt (it is the durable answer, and a replay must stay
  recognisable); iterating receipts inside the harvest instead of rows (the harvest reads a job's
  own state directory, which is gone with its row); a new error code (every `outcome_unknown`
  receipt already carries `readiness_unknown`, and a new wire name is a contract change for one
  case).
- **The socket, and why `claimed_by` is checked** — the probe asks THIS dashboard's agent socket,
  and "a failed probe counts as alive" does not help on the wrong socket: that probe SUCCEEDS and
  answers "no such session". A parent's requests directory depends only on its root and id, not on
  its registry, so two registries holding one project at one root (a scratch `--registry` used for
  live testing, say) share it, and the second broker would read the first's live job as dead. The
  devbox session argued the registry/socket pairing makes that a boundary; the review showed it is
  reachable, so a receipt whose claiming process is alive and is not this one is left alone, for
  the dashboard that owns it. Two dashboards on ONE registry with different sockets stay safe here,
  because the row still exists.
- **Id reuse fails safe** — an id is reused after retirement, so a live row can hold a retired
  child's id. Then "a row names this id" skips a genuinely orphaned receipt, and, with the same
  root, the recorded `tmux_session` (`pm-<id>-<hash of id and root>`) is the live namesake's and
  reads alive. Both leave the receipt alone. Neither can flip the other way: a job's row keeps its
  id for its whole life (a rename changes the label, never the id), so a live job always has a row
  with `session.id`, or a live `tmux_session`.
- **Evidence** — tests: answered when row and terminal are gone; left alone when the terminal is
  alive, the probe fails, a client is attached, the receipt is a chat's, another live process
  claimed it, it is younger than the grace, a row still names the child, or the sweep ran within
  30s; and `refresh` runs it. Each of those guards was removed in turn and a test failed. `has_job`
  is a backstop (`ready` is written only after the row exists) and is not separately tested.
- **Limit** — the sweep reads up to 256 receipts per parent every 30s, most of them long final.
  shortcut: no cache of ids already seen final; add one if a parent's directory grows large.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

