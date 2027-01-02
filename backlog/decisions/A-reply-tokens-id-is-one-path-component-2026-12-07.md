---
id: decision-115
title: A reply token's id is one path component (2026-12-07)
date: '2027-01-02T10:56:06Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Agent-to-agent messaging" group in `docs/decisions.md`.

- **Decision** — `ReplyToken::parse` requires the id half to be a single path component: non-empty,
  not `.` or `..`, no `/`, `\`, NUL or control byte, at most `ID_MAX` (128) bytes. And `--ack`
  COMPARES rather than joins: it reads each outbox file and matches the token INSIDE it, so the
  argument never becomes a path at all.
- **Evidence** — the first cut checked only the NONCE, so the id was entirely unconstrained. Found
  by review, then proved: `/tmp/escaped.<16 hex>` and `../../../../etc/passwd.<16 hex>` both parse.
  `Path::join` with an ABSOLUTE path DISCARDS the directory it is joined to, so this was an
  arbitrary file delete through `--ack` (`remove_file` on the joined path, reported as "dropped",
  exit 0) and an arbitrary directory create plus file write through `--reply`, because
  `state::write_atomic` does `create_dir_all`. It is a CONFUSED DEPUTY: the far agent chooses the
  token, and the collector's own ack performs the delete.
- **THE TEST TAUGHT THE AUTHOR THE GUARD WAS SOUND, which is the part worth remembering.** Its
  inputs were `../../../../etc/passwd`, `pmtui/../../secrets`, `pmtui`, `pmtui.notevenhex` and `""`
  — every one refused by the NONCE check, none by anything resembling a component check. It passed
  against the vulnerable code AND against a build with the id check removed. A guard's test must
  carry an input that ONLY that guard can refuse: the inputs now all end `.<16 hex>`.
- **Rejected: validating in `run_ack` alone.** `--reply`'s write path joins a token too, and that
  is the half an attacker reaches first. One validation site in `parse` covers both.
- **Rejected: keeping the filename join with the id hardened.** Comparing is LESS code than the
  join plus its guard, and it fixes a second bug for free: a file whose name disagreed with its
  body was listed under its inner token and was then undeletable, so the sender acked, got exit 0,
  and had the reply typed into a human's pane again on every poll for ever.
- **Consequence** — `--ack` now drops EVERY copy of a token and reports failures after the scan
  instead of ending it; two sessions holding one token used to leave the second redelivered for
  ever, and one unremovable file hid every later session's copy.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

