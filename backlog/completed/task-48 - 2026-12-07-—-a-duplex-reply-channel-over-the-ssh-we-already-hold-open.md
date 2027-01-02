---
id: TASK-48
title: 2026-12-07 — a duplex reply channel over the ssh we already hold open
status: Done
assignee: []
created_date: '2027-01-02T11:01:46Z'
labels:
  - journal
dependencies: []
ordinal: 48000
workflow_history:
  - at: '2027-01-02T11:01:47Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `pmtui serve --stdio` (`src/bin/pmtui/serve_cli.rs`), the far end of the
cross-host reply channel. `src/message.rs` gains `SERVE_PROTOCOL`, `ServeLine` and `ClientLine` as
pure JSONL frames; `src/remote/host.rs` gains `serve_argv`, the 9th ssh builder. `drop_token` is
extracted from `run_ack` and shared, so an ack over the channel takes the same path checks as one
on a command line.

**Why** — the human asked for a server so the two machines could talk both ways. A listening server
is impossible for this pair, which is a fact about the network rather than a design preference:
measured, the devbox (10.189.195.171) cannot reach the laptop (192.168.4.98) on port 22 or on an
arbitrary high port, so a dashboard that listens is unreachable and a listening socket would only
move the socket. The connection has to be opened by the reachable side and held open — which ssh
already does, already authenticates, and already multiplexes.

**Evidence** — driven as a real process against a scratch registry, no ssh: `ready` frame first
with `protocol: 1`; the queued reply announced ONCE, its multi-line body escaped into ONE frame; a
second reply that appeared WHILE the channel was open pushed immediately without re-announcing the
first; an ack on stdin deleting exactly that file and leaving the other; and exit 0 when stdin
closed, so a dead dashboard leaves no orphan. `cargo test` 2709 passed, 0 failed; fmt, clippy
`-D warnings`, `cargo audit` and `repo_contract_test.sh` all clean.

**A pre-existing gap found on the way** — `every_ssh_form_shares_one_connection` omitted
`panes_argv` and `has_session_argv`, which is the same omission its own comment warns about one
layer down ("leaving it out let the claim pass its own test while being untrue"). `panes_argv` runs
on every poll, so it was among the most frequent of all of them. All four forms are in the loop now
and all pass, so the gap was in what the test checked rather than in the behaviour.

**What review caught, and it rewrote the design** — six defects, all in the region no test
executed, which is the same problem twice: `scan_once` and `pump` reached for `std::io::stdin`
/`stdout`, so only a live process could find anything there. (1) THE CACHE LOST A REPLY. The outbox
file is named for the token, so a second reply under one token overwrites the first, and a
token-keyed cache never announced the new contents — so having the channel cost a reply, the
inverse of what this entry first claimed. (2) It could not prevent duplicates anyway: a MISSING
registry reads as `Ok(empty)`, which cleared the cache and re-announced everything. (3) "A dead
dashboard leaves no orphan" was false — `write_all` on a full pipe blocks, and 16 replies at 8 KiB
exceed a 64 KiB pipe, so the process stayed alive and blocked after stdin closed; every write error
was discarded too. (4) A continuous ack stream starved the scan, measured at 20 acks/second. (5)
One non-UTF-8 byte ended the channel with exit 0, indistinguishable from an orderly shutdown. (6)
An entry whose token `drop_token` refuses was announced anyway, so it was UNDELETABLE and
re-announced by every future channel.

The fixes: the far-side cache is GONE (the dashboard holds the delivered-set by construction, since
an ack arrives only once the text is in a pane), `SCAN_INTERVAL` is 1s to pay for the chatter, a
write failure ends the channel, the drain has ONE deadline for the whole batch, the reader converts
lossily so a bad byte is a skipped frame, unackable entries are not announced, and the registry is
read once per ack batch with its failure reported. `pump` and `read_lines` take their streams, so
all of that is unit-tested rather than experimented on. Review also found my refactor had reordered
`run_ack` to read the registry before validating the token, and that `serve_argv` — the only
long-lived ssh form — had no keepalive, which on a NAT leaves a half-open channel neither end can
distinguish from a quiet host.

**Found by my own new test, after the review** — on `Disconnected` the loop returned immediately,
DISCARDING the acks already collected in that batch. A dashboard that acked and then closed (an
ordinary shutdown) left the entry on disk to be delivered a second time.

**Follow-ups** — NOTHING DELIVERS A REPLY INTO A PANE YET, and this must not be read as a working
feature. The dashboard client and the invite check are one change, not two: the collector is the
first thing that types a reply into a human's pane, and nothing reads `reply-invites/` today, so no
nonce is checked by anybody and every parseable outbox file on a far host would be deliverable,
forgeries included. Also still open from the previous entry: `OutboxReply::from` is writer-declared
so the replier must be named from the invite's `peer`; the invite directory has no prune; a
malformed token exits 1 where the table says 2. And there is no over-ssh proof — that needs this
build on the devbox, against a scratch session only.
<!-- SECTION:FINAL_SUMMARY:END -->
