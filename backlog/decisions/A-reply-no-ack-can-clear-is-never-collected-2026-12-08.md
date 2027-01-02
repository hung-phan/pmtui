---
id: decision-73
title: A reply no ack can clear is never collected (2026-12-08)
date: '2027-01-02T10:55:20Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `fleet::fetch_outbox` drops every reply whose TOKEN does not parse
  (`ReplyToken::parse`), before the count cap. `message --outbox` still LISTS them, which
  `AGENTS.md` pins.
- **Narrowed after review (same day).** The first cut filtered on `OutboxReply::refusal`, which
  covers three arms, and only ONE of them is unackable. Empty text and text over `OUTBOX_TEXT_MAX`
  have a token that parses, so `collect::plan` matches them to their invitation and the ack deletes
  the far file — the self-healing path. Filtering them here instead left the far side re-offering
  them for ever AND silenced `DROP_TOO_LONG`, the only drop reason a human sees and the one that
  loses prose a human wrote.
- **And `plan` gained the arm the narrowing assumed it had.** A review found it had no empty-text
  arm at all: a whitespace-only reply under an open invitation was DELIVERED, spending one of a
  peer's turns on an envelope with no body. It is now dropped SILENTLY and acked — silently
  because nothing a human wrote is lost, unlike the over-long case. `message --reply` already
  refuses empty text at the write, so such a file is hand-planted, which is exactly the class the
  collector is responsible for. The push leg's filter
  (`serve_cli::scan_once`) is `refusal()`-wide and is left alone: it drops nothing durable, because
  the far outbox keeps the file until the POLL collects and acks it.
- **Why** — a reply whose TOKEN is not a token cannot match an invitation, so `collect::plan` takes
  its forgery arm and queues an ack; the far `--ack` refuses it on `ReplyToken::parse` BEFORE
  touching the directory, so the file survives its own deletion and the next poll lists it again. A
  blocking ssh round trip per poll per planted file, for as long as any invitation is open, with
  nothing on screen. The PUSH leg (`serve_cli::scan_once`) already had this filter.
- **Rejected** — filtering in `run_outbox`, which the reviewer proposed. `AGENTS.md` states the
  opposite as a rule: `--outbox` lists every parseable file, forgeries included, because the nonce
  is checked by the COLLECTOR on the sender's machine. The bound belongs where the reading happens.
- **Evidence** — `an_outbox_reply_whose_token_is_not_a_token_is_never_collected`, red on revert.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

