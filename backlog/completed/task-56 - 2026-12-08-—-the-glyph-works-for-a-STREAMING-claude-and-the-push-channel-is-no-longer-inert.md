---
id: TASK-56
title: >-
  2026-12-08 — the glyph works for a STREAMING claude, and the push channel is
  no longer inert
status: Done
assignee: []
created_date: '2027-01-02T11:01:54Z'
labels:
  - journal
dependencies: []
ordinal: 56000
workflow_history:
  - at: '2027-01-02T11:01:55Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**Two things, and the first is a fix for a fix.** v0.3.7 shipped the remote working-status change
and the human reported the glyph STILL wrong. They were right, and the reason is specific to the
engine: claude keeps its composer box on screen for the whole turn, so `classify_pane_styled` reads
a STREAMING claude pane as Idle. "Only Busy counts" is sound for codex, which paints an explicit
banner, and useless for claude.

What separates streaming from idle is MOVEMENT above the prompt row. `message --list` now takes two
captures `ACTIVITY_RECHECK` (400ms) apart and reports `working: true` when `idle_fingerprint` moved
between them — that function hashes only above the last prompt row, so the composer and the
footer's clock and context counter cannot fake work. One sleep for the whole fleet, not one per row.
Still means NOT KNOWN, never `false`: one short window is weaker evidence than the dashboard's
cross-tick gate, and claude can sit silent through a tool call.

**Verified on the human's own session**, which is the only test that counted: `working: true` on
four consecutive samples while it was actually working, and `null` when idle. A fixture gave a
false positive and it was the FIXTURE — it cleared and redrew, so every frame entered scrollback
and the capture genuinely moved. A real TUI redraws in place, which is why the real idle pane read
`null`.

**Second: the duplex channel has a client.** `serve_argv` has existed, tested, with no caller since
it landed, so collection was the 2-second poll and the docs said so. `serve_channel` now holds
`serve --stdio` open per host while an invitation is open and merges pushed replies into the same
map the poll fills. It MERGES where the poll REPLACES, which cannot lose a reply: the far outbox is
durable until acked, so a replace that races a push is re-listed, and a duplicate is dropped by
`plan`'s `(host, token, at, body)` key.

**What the client refuses**, each because the alternative puts an unknown machine's bytes in a
human's pane: a `Reply` before the greeting, a protocol it does not know, and any unreadable frame.
The poll keeps running underneath, so ending a channel costs latency and never a reply.

**The first cut of the client was INERT, and my "proof" was of a configuration the code did not
use.** It passed `Stdio::null()` for stdin, so ssh forwarded EOF at once and the far `serve` wrote
its greeting, ran ONE scan and exited — a duplicate of the outbox fetch the poll had just run, for
an extra ssh exec and remote process per host every two seconds. My over-ssh check had held stdin
open from a shell pipeline, which is exactly why it looked like a push. Review caught it; measured
both ways afterwards, `< /dev/null` exits inside a second and held-open stays up.

**And once stdin was held open, the client could not end itself.** It checks `collect` only after a
line arrives, and a far side with an empty outbox writes nothing after its greeting — so it would
block in `read_line` for ever, leaking a thread, an ssh session and a remote `serve` per host. The
POLL thread owns the child now and kills it when collecting stops. The unit test for this feeds a
cursor that always has a line ready, so it proves the guard exists and NOT the silent case.

**Proven on two real machines, through the actual code path**: a far `serve` stayed up 36 seconds
while an invitation was open, where the first cut died in under one; a reply written there after the
dashboard was already running reached the local pane wearing its envelope; and removing the
invitation ended the far process while the dashboard kept running. The far registry was substituted
through a wrapper on `bin` — `serve_argv` carries no `--registry` — which is the one part not
exercised exactly as shipped.

**The recheck also exposed a latent race in two acceptance waits**, and the product was never
involved: `spawn.rs` waited for a redirect's output file to EXIST, which is true the instant the
child starts writing, and then parsed it. The 400ms made the window wide enough to read `""` on CI.
Both waits require CONTENT now.

**And the test that should have caught the inert channel took two attempts.** My first was flaky
1-in-3 AND useless: a stub prints its reply whether stdin is open or not, so it could never have
seen the defect. The discriminator is structural, so it asserts the spawned child keeps a PIPED
STDIN attached — false for `Stdio::null()` and for a `.take()`n handle alike. `tend_serve_channel`
is split out of the poll thread for the same reason `drain_reply_mail` was: the decision is the
testable part.

**What is still NOT fixed, and 400ms cannot fix it.** Claude can sit silent above the prompt
through a long tool call, and then `working` is `null` and the row shows the idle glyph. That is the
reported complaint's shape for a quiet `Bash` call, and closing it needs the dashboard to keep a
cross-poll gate on the far side's answer rather than a longer sleep.
<!-- SECTION:FINAL_SUMMARY:END -->
