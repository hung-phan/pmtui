---
id: decision-113
title: The cross-host reply channel is stdio over the held-open ssh (2026-12-07)
date: '2027-01-02T10:56:03Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Agent-to-agent messaging" group in `docs/decisions.md`.

- **Decision** — `pmtui serve --stdio` on the far host, spawned by the dashboard over the ssh
  master every other form already shares (`RemoteHost::serve_argv`, the 9th builder). One JSON
  object per line each way: `ServeLine::{Ready,Reply}` out, `ClientLine::Ack` back.
  `SERVE_PROTOCOL` is carried in the `Ready` frame.
- **Evidence** — a listening server was offered and is IMPOSSIBLE for this fleet, not merely
  awkward. Measured: the laptop is `192.168.4.98` (private LAN behind NAT), the devbox is
  `10.189.195.171` (corp), and a `/dev/tcp` probe from the devbox to the laptop fails on port 22
  AND on an arbitrary high port. A dashboard that listens is unreachable, and a listening socket
  does not fix unreachability — it only moves the socket. So the connection must be OPENED by the
  reachable side and then held open, which is what makes one pipe carry both directions.
- **IT TAILS THE OUTBOX, IT DOES NOT REPLACE IT**, and that is what keeps the protocol small
  enough to trust: the outbox stays the durable queue, so a reply written while no dashboard runs
  is still collected later by `--outbox`. Losing the channel costs LATENCY, never a reply.
- **Rejected: a TCP server on the devbox** that the laptop dials. It works directionally, but it
  adds a listening socket on a corp host, its own authentication (ssh no longer does it for us),
  and a lifecycle — and it is still dead whenever the laptop is not connected, so it buys nothing
  over stdio. It would also trigger the exposure rule and `builder-security`.
- **Rejected: polling `--outbox` only.** Kept as the fallback rather than the primary: it costs a
  round trip per host per interval and delivers no sooner than the next one. BUT AS SHIPPED IT IS
  THE ONLY LEG — `serve_argv` has no caller, so the dashboard collects by polling and a reply's
  latency is `POLL_INTERVAL`, not the channel's. The channel is written and tested; wiring its
  client is the remaining step, and until then do not read this entry as describing push latency
  the product has.
- **The cost, stated** — a cross-host reply still arrives only while a dashboard runs. That is the
  NAT, not the transport, and no design on this pair removes it.
- **THE FAR SIDE KEEPS NO MEMORY OF WHAT IT ANNOUNCED**, and that is the design. The first cut
  cached announced tokens so an undeliverable reply was not re-sent. Review showed the cache could
  not do its job and did cause a loss: the outbox file is named for the TOKEN, so a second reply
  under one token OVERWRITES the first, and a token-keyed cache then never announced the new
  contents — the polling fallback delivered what the fast channel ate, so HAVING the channel cost a
  reply. It could not prevent duplicates either: it dies with the process, so a restart
  re-announces everything still queued, and a scan that read an empty registry (a MISSING file is
  `Ok(empty)`) cleared it and re-announced. The dashboard holds the delivered-set by construction,
  because an ack arrives only once the text is in a pane. `SCAN_INTERVAL` is 1s rather than 250ms
  to pay for the chatter that buys.
- **Verified as a real process**, scratch registry, no ssh: `ready` first; a reply that appeared
  WHILE the channel was open pushed immediately; a multi-line body escaped into ONE frame; an ack
  on stdin deleting exactly that file; and exit 0 when stdin closes.
- **"A DEAD DASHBOARD LEAVES NO ORPHAN" NEEDED QUALIFYING, and review falsified it as first
  written.** `write_all` on a FULL pipe blocks, and 16 queued replies at 8 KiB each — one session,
  inside `OUTBOX_MAX_ENTRIES` — exceed a 64 KiB pipe, so a dashboard that stopped READING left the
  far process alive and blocked in `write` even after stdin closed. Every write error was also
  discarded, so a channel whose reader had died span at the scan interval for ever. A write failure
  now ENDS the channel. A reader that is alive but not draining still blocks, which is ordinary
  backpressure and correct — but it is not "stdin closing is the only exit", and the source no
  longer says so.
- **Consequence** — `drop_token` is SHARED by `--ack` and the channel, so the channel cannot become
  a second way in with weaker path checks than the CLI. A test proves it refuses
  `/tmp/x.<16 hex>` too. And `serve` DELIVERS NOTHING: typing into a pane happens on the sender's
  machine through the same gate `s` uses, because that is where the pane and its `input.lock` are.
- **THE CLIENT LANDED 2026-12-08, and the measurement above is what it buys.** `serve_channel`
  holds `serve --stdio` open per host while an invitation is open and MERGES every pushed reply
  into the same map the poll fills; `consume_serve_lines` is split out so every arm is testable
  without ssh. It MERGES while the poll REPLACES, which cannot lose a reply — the far outbox is
  durable until acked, so a replace that races a push is re-listed next poll, and a duplicate is
  dropped by `plan`'s `(host, token, at, body)` key. The client ENDS the channel on an unreadable
  frame, on a protocol it does not know, and on a `Reply` that arrives before the greeting: each of
  those means the far end is not speaking what we think, and its next frame would otherwise reach a
  human's pane. The poll keeps running underneath, so ending a channel costs latency and never a
  reply. Proven over real ssh: `{"kind":"ready","protocol":1}`, then the reply pushed seconds after
  the far agent wrote it, with no poll involved. Acks still travel on the poll, so the far side
  re-announces for up to one interval — absorbed by the client's dedupe.
- **THE FIRST CUT OF THE CLIENT WAS INERT, and the "proof" was of a configuration the code did not
  use.** It spawned ssh with `Stdio::null()` for stdin, so ssh forwarded EOF at once, the far
  `serve` took its `hung_up` path, wrote `Ready`, ran ONE scan and exited — a byte-for-byte
  duplicate of the outbox fetch the poll had just run, costing an ssh exec and a remote process per
  host per interval to buy nothing, with `serve_argv`'s keepalive options dead. My own over-ssh
  check held stdin open from a shell pipeline, which is why it looked like a push. MEASURED BOTH
  WAYS AFTERWARDS: with `< /dev/null` the far side exits inside a second; with stdin held it stays
  up. Found by review.
- **AND THE CLIENT CANNOT END ITSELF,** which is why `end_serve_channel` is called from the POLL
  thread. `consume_serve_lines` checks `collect` only after a line arrives, and a far side with an
  empty outbox writes NOTHING after its greeting — so once stdin was held open the thread blocked
  in `read_line` for ever and leaked a thread, an ssh session and a remote `serve` per host. The
  poll thread owns the child and kills it when collecting stops. The unit test for this feeds a
  `Cursor` that always has a line ready, so it proves the guard exists and NOT the silent case;
  the silent case is proven on real machines, below.
- **PROVEN ON TWO REAL MACHINES, with the actual code path.** A far `serve` stayed up 36 seconds
  while an invitation was open, where the first cut died in under one; a reply written on the far
  host after the dashboard was already running reached the local pane wearing its envelope; and
  removing the invitation ended the far process while the dashboard kept running. The far registry
  was substituted through a wrapper on `bin`, because `serve_argv` carries no `--registry` — the
  same substitution the outbox leg's proof used, and the only part not exercised as shipped.
- **A PUSHED FRAME IS BOUNDED PER LINE (`MAX_SERVE_LINE`),** not only by count. `read_line` is
  unbounded and the writer is on another machine: one enormous line, or a line with no newline at
  all, would grow the dashboard's heap. An over-long or truncated frame ends the channel, like any
  frame the client cannot read.
- **CLOSED BY THE NEXT ENTRY** — this shipped with nothing reading `reply-invites/`, so for a
  while no nonce was checked by anybody. The collector and that check landed as ONE change,
  because the collector is the first thing that types a reply into a human's pane.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

