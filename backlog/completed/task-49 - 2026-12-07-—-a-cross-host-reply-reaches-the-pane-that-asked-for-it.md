---
id: TASK-49
title: 2026-12-07 — a cross-host reply reaches the pane that asked for it
status: Done
assignee: []
created_date: '2027-01-02T11:01:47Z'
labels:
  - journal
dependencies: []
ordinal: 49000
workflow_history:
  - at: '2027-01-02T11:01:48Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the last leg. `src/bin/pmtui/collect.rs` decides what to do with what a far host
offers; `src/bin/pmtui/app/replies.rs` types it into the local pane through the same gate `s` uses
and acks afterwards. `RemoteHost` gains `outbox_argv` and `ack_argv`; `RemoteFleet` collects on its
existing poll thread and drains the dashboard's queued acks there, so no ssh touches the render
path. `refresh` runs one delivery pass per tick.

**Why** — every piece before this wrote or carried a reply; nothing delivered one. And nothing read
`reply-invites/` at all, so the 64-bit nonce was decoration: an outbox is ordinary agent-writable
state on a machine this dashboard does not own, and any agent there could have planted a file
naming any token and had it typed into a human's pane.

**What holds** — nothing uninvited, expired, or from a host the invitation does not name is ever
delivered; all of those are acked so the far side stops offering them. The replier is named from the
invitation's `peer`, never from the reply's self-declared `from`. The ack goes out only after the
text is in the pane, because the far side re-offers until acked and acking first would lose the
reply. The delivered-set is keyed on `(host, token, at, body)` rather than the token alone — the far
outbox names its file after the token, so a second reply under one token overwrites the first and a
token-keyed set would silently lose it, which is exactly the defect the far side's own cache had.
Both extra ssh legs are skipped while no invitation is open.

**Evidence** — 10 tests in `src/bin/pmtui/tests/replies.rs` and 10 in `tests/collect.rs`, covering
the forgery, wrong-host, expired, already-delivered, unresolvable-session and failed-send arms.
`app/replies.rs` measures 100/100/100 locally and `collect.rs` 98.0/100/98.1. `cargo test` 2765
passed, 0 failed; fmt, clippy `-D warnings`, `cargo audit` and the repo contract clean.

**Two things measurement corrected** — pruning invitations BEFORE planning deleted an expired one
before `plan` could see it, so its reply was never acked and lingered on the far host; the prune
runs after the pass now. And my first test for the "session does not resolve" arm removed the
session from the registry, which cannot reach it at all: invitations are located THROUGH the
registry, so they simply stop being loaded. The arm is reachable by an invitation whose `from` names
a session that does not resolve, which is what the test does now.

**And five things an independent review corrected, two of them silent data loss.** A green suite
saw none of them.

1. The invitation recorded the host AS THE AGENT TYPED IT while the collector compared
   `RemoteHost::display()`. `message --to <peer>@<host>` accepts either spelling, so a message
   addressed by ssh target to a labelled host was answered, collected, read as "came from the wrong
   host", ACKED — which deletes the far file — and reported delivered to both agents. Both sides are
   the ssh target now, which is also the only unique one: labels can collide.
2. `OUTBOX_TEXT_MAX` equalled the pane gate's `SEND_MAX_BYTES`, so a reply of 8087..=8192 bytes was
   accepted by `--reply`, framed with its envelope, refused at 2 Hz for an hour, and then acked away
   by the expiry arm. The cap is now the gate minus a 2 KiB `ENVELOPE_RESERVE`, held by a
   compile-time assertion across the two crates, and the collector drops anything over it.
3. The collector bounded each outbox FILE but not the COUNT, so planted files became megabytes
   parsed per poll and one blocking ssh ack each on the poll thread. Three caps now
   (`OUTBOX_ANSWER_MAX`, `OUTBOX_COLLECT_MAX`, `ACKS_PER_POLL`).
4. The envelope said "no reply route: this machine is not in your hosts list", which is false — the
   host is configured, which is how the conversation started. It now prints the runnable
   `--to <peer>@<host>`.
5. `a_reply_to_an_autopilot_session_reads_its_own_dial` pinned nothing: `driven` is read only in
   `send_decision`'s dead-pane arm and only picks between refusal wordings, so the test passed with
   the dial hardcoded either way. It asserts the wording on a dead pane now. Each of the five new
   tests was checked by reverting its own guard and watching only that test fail.

Also: a drop no longer writes a status line (an agent replanting one file per poll owned the status
bar at 2 Hz) except the over-long one, which is the only drop that loses prose; `serve_argv` is
noted as having NO caller, so collection is the poll and its latency is `POLL_INTERVAL`, not the
channel's; and the in-memory `delivered_replies` is documented as re-typing rather than losing a
reply across a restart.

**Follow-ups** — a reply still arrives only while a dashboard is running, which is the NAT rather
than the design. No over-ssh proof yet: that needs a build on the devbox against a scratch session.
A malformed token still exits 1 where the table says 2. The duplex channel's client is unwritten.
<!-- SECTION:FINAL_SUMMARY:END -->
