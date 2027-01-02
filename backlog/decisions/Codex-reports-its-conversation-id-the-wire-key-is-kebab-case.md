---
id: decision-38
title: Codex reports its conversation id; the wire key is kebab-case
date: '2027-01-02T10:54:43Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Worker launch and the codex identity" group in `docs/decisions.md`.

- **Decision** — codex is told no conversation id. Its `notify` hook's `agent-turn-complete`
  payload carries one, and the launch greps it into `ProjectPaths::codex_conversation_id`
  (`src/worker/launch.rs:618`). `src/state/codex_identity.rs` owns the one UUID contract
  (`UUID_ERE`, shared with the hook's `grep`).
- **Evidence** — the legacy notify payload is re-serialized as `UserNotification` with
  `rename_all = "kebab-case"`, so the key is `thread-id` — NOT the snake_case internal
  `HookEventAfterAgent`. A fixture written from the wrong struct once pinned a pattern the real
  hook could never match and shipped green.
- **Rejected** — a worker-authored `conversation_id` on codex: it would outrank the engine and
  could name another session's conversation. Also rejected: reading a running engine's own files
  — `/proc` scraping is Linux-only and races the engine's startup.
- **Consequence** — the writer and the reader share one regex so they cannot drift. The grep
  matches a whole UUID layout and `head -n1` lands before the agent-controlled fields, and the
  capture is sequenced with `;` so it can never break the turn byte. pmd reconciles the id on
  EVERY tick, not only at relaunch, so a live session is never left with an empty ledger for a
  claim to win. An id arrives only after the first completed turn, and one that does not parse
  is "not known yet" — never an argument.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

