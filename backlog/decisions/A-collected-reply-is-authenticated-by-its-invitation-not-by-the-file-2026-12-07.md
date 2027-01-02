---
id: decision-112
title: >-
  A collected reply is authenticated by its invitation, not by the file
  (2026-12-07)
date: '2027-01-02T10:56:02Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Agent-to-agent messaging" group in `docs/decisions.md`.

- **Decision** — `src/bin/pmtui/collect.rs` decides, `src/bin/pmtui/app/replies.rs` delivers. A
  reply a far host offers is typed into a pane ONLY when this dashboard holds an OPEN `ReplyInvite`
  for its token, written when the message went out and carrying a 64-bit nonce. Anything else —
  uninvited, expired, from a host the invitation does not name, or already delivered — is ACKED
  WITHOUT DELIVERY, so the far side stops offering it.
- **Evidence** — an outbox is ordinary agent-writable state on a machine this dashboard does not
  own, so any agent there can plant a file naming any token with `echo` and never touch the CLI.
  Until this landed every parseable outbox file would have been typed into a human's session.
  `OutboxReply::from` is declared by the writer too, so the replier is named from the INVITATION's
  `peer` and the file's own `from` decides nothing.
- **THE ACK COMES AFTER THE PANE, NEVER BEFORE.** The far side re-offers until acked, so a refused
  delivery is simply offered again — while acking first would lose the reply outright. A refused
  gate is therefore not a failure: `send_decision` legitimately refuses for as long as a human is
  attached, a dialog is up or a draft is unsent, which is the common case rather than the rare one.
  A FAILED SEND is handled the same way for the same reason, though it is reported.
- **THE DELIVERED-SET IS KEYED ON `(host, token, at, body)`**, never the token alone. The far
  outbox names its file after the token, so a peer replying twice under one token OVERWRITES the
  first — a token-keyed set would read the second as already-delivered and lose human-written
  prose. That is the same defect the far side's own cache had, one layer up. It lives on the
  DASHBOARD by construction: an ack only goes out once the text is in a pane, and only this process
  knows that.
- **NO ssh ON THE RENDER PATH.** The poll thread collects (`message --outbox --json`) and sends the
  acks the dashboard queues; `refresh` only plans and types. Both extra legs are switched off
  entirely while no invitation is open, which the dashboard answers from local files for free — a
  fleet with no cross-host conversation in flight pays nothing for this existing.
- **Rejected: pruning invitations before planning.** It deleted an expired invitation before `plan`
  could see it, so its reply was never recognised and never acked, and sat on the far host until
  that outbox's own 16-entry cap aged it out. The prune runs AFTER the pass.
- **THE HOST KEY IS THE ssh TARGET ON BOTH SIDES, and getting this wrong DESTROYED a reply.**
  `message --to <peer>@<host>` resolves a host by label OR by ssh target, deliberately — an
  envelope carries the ssh target because the sender cannot know what the recipient calls a
  machine. The invitation recorded WHAT THE AGENT TYPED, and the collector compared it against
  `RemoteHost::display()`, so a message addressed by ssh target against a host with a label was
  answered, collected, read as "came from the wrong host", ACKED (which deletes the far file) and
  reported as delivered to both agents. The ssh target is also the only UNIQUE one: two configured
  entries may share a label, which would let host B answer an invitation issued to host A — the
  `(host, id)` collision again, one layer out. Found by review; two tests pin the direction.
- **A REPLY THE PANE GATE CANNOT EVER TAKE IS DROPPED, not retried for ever.** The retry
  discipline above assumes every refusal becomes satisfiable, which is true of an attached human
  and false of `send_precheck`'s length refusal. `OUTBOX_TEXT_MAX` was `SEND_MAX_BYTES`, so a reply
  of 8087..=8192 bytes was accepted by `--reply`, framed with its ~110-byte envelope, refused at
  2 Hz for an hour, and then acked away by the expiry arm: silent loss, both agents told
  "delivered". Fixed at the WRITE side — the cap is now the gate minus `ENVELOPE_RESERVE`, so the
  far agent is refused where it can still split the reply — and the collector drops anything over
  that cap, since only a planted file or a skewed build can produce one. A compile-time assertion
  holds the arithmetic across the two crates.
- **MOST DROPS ARE SILENT; the over-long one is not.** Every re-offer of a delivered reply is a
  drop, and a far agent replanting one file per poll would otherwise hold this machine's status bar
  at 2 Hz. The over-long arm is the only drop that loses prose a human wrote, so it is worth the
  same exposure.
- **THE COLLECTOR BOUNDS THE COUNT, not just the file.** `OUTBOX_MAX_ENTRIES` is enforced in
  `write_outbox_reply`, which a planted file never goes through, so N files became N megabytes
  parsed per poll AND N sequential blocking ssh acks on the poll thread — a far agent could stall
  its own host's rows for minutes with `echo`. `OUTBOX_ANSWER_MAX`, `OUTBOX_COLLECT_MAX` (64) and
  `ACKS_PER_POLL` (16) bound all three; the leftover acks are re-queued by the next pass.
- **A RESTART RE-TYPES, it does not lose.** `delivered_replies` dies with the process, so a restart
  inside the ack's two-second window delivers one reply twice. Deliberate: the durable record is
  the far outbox, so the only two options are a duplicate turn and a lost one, and re-reading a
  peer's answer costs a turn while losing it costs the conversation.
- **PROVEN ON TWO REAL MACHINES (2026-12-08)** — send, reply, collect and ack, over the real ssh
  with the real CLIs: the far `--reply` returned 0, `--outbox` over ssh returned the reply intact,
  `--ack` reported `dropped` and the next `--outbox` returned `[]`. The invitation recorded the ssh
  TARGET, which is what makes the collector match it, and the reply's own `from` (`helper`)
  DIFFERED from the invitation's `peer` (`agent-manager`) — a live case of the rule that the file's
  self-declared sender decides nothing. NOT proven there: `plan` and the typing into a pane, because
  a dashboard-driven run needs a far session in the DEFAULT registry (`outbox_argv` carries no
  `--registry`) and that means a row in a human's live fleet.
- **Consequence** — `reply-invites/` is now read as well as written, and bounded. The remaining
  limit is the one this cannot close: a reply arrives only while a dashboard is running, which is
  the NAT rather than the design.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

