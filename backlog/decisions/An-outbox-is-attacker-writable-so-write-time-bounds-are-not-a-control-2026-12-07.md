---
id: decision-114
title: >-
  An outbox is attacker-writable, so write-time bounds are not a control
  (2026-12-07)
date: '2027-01-02T10:56:05Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Agent-to-agent messaging" group in `docs/decisions.md`.

- **Decision** — the collector bounds what it READS: `read_outbox_dir` skips anything that is not a
  regular file and anything over `OUTBOX_FILE_MAX`, and `render_outbox_plain` replaces every
  control byte in the token, the sender and the body.
- **Evidence** — `OutboxReply::refusal` bounds text at 8 KiB at WRITE time, which bounds nothing: an
  outbox directory is ordinary agent-writable state, so a local agent plants a file with `echo` and
  never touches the CLI. `read_json` is `read_to_string`, so a 500 MB plant is held whole in memory
  and shipped over ssh, and a FIFO — or a symlink to one — named `x.<16 hex>.json` BLOCKS THE
  READER FOREVER, hanging the poll that called it. Found by review.
- **STILL OPEN, and stated rather than implied** — nothing reads `reply-invites/` yet, so the nonce
  that makes a forgery useless is not checked by anybody. `ReplyInvite::is_open` has no production
  caller. Until the collector lands, EVERY parseable file in every non-job session's outbox is
  listed to the caller, forgeries included, with no TTL check. `OutboxReply::from` is also
  self-declared by the writer, so the collector must name the replier from the invite's `peer`, not
  from the file. The invite directory has no prune either, while the outbox has a 16-entry cap.
- **Consequence** — the doc comment on `run_outbox` says this in source, because an earlier version
  claimed the collector "matches tokens against its own invitations" and described code that does
  not exist.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

