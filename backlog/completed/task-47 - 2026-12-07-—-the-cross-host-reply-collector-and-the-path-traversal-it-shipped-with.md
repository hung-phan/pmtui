---
id: TASK-47
title: >-
  2026-12-07 — the cross-host reply collector, and the path traversal it shipped
  with
status: Done
assignee: []
created_date: '2027-01-02T11:01:45Z'
labels:
  - journal
dependencies: []
ordinal: 47000
workflow_history:
  - at: '2027-01-02T11:01:46Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `pmtui message --outbox` lists every reply waiting on this host and
`--ack <token>` drops one. `src/message.rs`: `ReplyToken::parse` now requires the id half to be ONE
path component, and `OUTBOX_FILE_MAX` bounds what a collector reads. `src/bin/pmtui/message_cli.rs`:
`run_ack` COMPARES the token inside each file instead of joining the argument onto a path, one
shared `outbox_dirs`/`read_outbox_dir` replaces the scan written twice, the listing sorts by
`(at, token)` so one-second ties are deterministic, and `render_outbox_plain` strips control bytes
from agent-authored text. HELP covers all five forms and no longer tells a cross-host recipient to
reply with `--to`.

**Why** — a cross-host reply cannot be a send back: the far side usually cannot open a connection
to the sender. Measured again on this pair — the devbox (10.189.195.171) cannot route to the laptop
(192.168.4.98) on ANY port, 22 and 7777 both fail — so the reply is PULLED, and these two forms are
what the collector reads and clears.

**What review caught, and it was severe** — `ReplyToken::parse` constrained only the NONCE, leaving
the id entirely unconstrained. `/tmp/escaped.<16 hex>` and `../../../../etc/passwd.<16 hex>` both
parsed, and `Path::join` with an absolute path DISCARDS the directory it is joined to: an arbitrary
file delete through `--ack`, and an arbitrary directory create plus file write through `--reply`
(`write_atomic` does `create_dir_all`). A confused deputy — the far agent chooses the token and the
collector's own ack performs the delete. Review also found that a filename/body mismatch made a
planted file undeletable, so the sender acked, got exit 0, and had the reply typed into a pane again
on every poll for ever; that an outbox is agent-writable state, so the 8 KiB write-time text bound
is no control at all, with a FIFO able to block `read_to_string` forever and hang the poll; and that
`cargo fmt --check` FAILED on the new code.

**The lesson worth keeping** — my test for that guard passed against the vulnerable build. Every
input it tried (`../../../../etc/passwd`, `pmtui/../../secrets`, `pmtui`, `pmtui.notevenhex`, `""`)
was refused by the nonce check, none by anything resembling a component check, and its docstring
concluded "no argument can name a file outside the outbox" — the exact false claim. A guard's test
must carry an input that ONLY that guard can refuse.

**Evidence** — the traversal was reproduced standalone (an absolute id joins to
`/tmp/escaped.<hex>.json`, discarding the outbox prefix) before being fixed. The two escape tests
FAIL against the unconstrained-id build, verified by reverting `id_is_one_component` and re-running.
36 `message_cli` tests and 33 `message` unit tests pass; `cargo fmt --check`,
`cargo clippy --all-targets -D warnings` and `cargo build --locked` clean.

**Follow-ups** — NOT done, and none of it should be read as working: nothing reads `reply-invites/`
yet, so no nonce is checked by anybody and every parseable outbox file is listed, forgeries
included; `OutboxReply::from` is self-declared, so the collector must take the replier from the
invite's `peer` instead; the invite directory has no prune; neither new dispatch arm in `main.rs`
has a test, which is ~51 lines against a 95% per-file gate; a malformed token exits 1 where the
table says 2; no arm can return 3 though a contended registry read should; `--ack`'s success
document is hand-rolled in `main.rs` rather than a `render_*`; and `MessageCli` now carries four
mutually-exclusive mode fields where one enum would make the illegal states unrepresentable. No
live over-ssh round trip has been run — the devbox's installed 0.3.6 has no `--outbox`.
<!-- SECTION:FINAL_SUMMARY:END -->
