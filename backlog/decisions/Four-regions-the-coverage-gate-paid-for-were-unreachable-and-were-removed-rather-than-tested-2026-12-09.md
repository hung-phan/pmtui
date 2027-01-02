---
id: decision-133
title: >-
  Four regions the coverage gate paid for were unreachable, and were removed
  rather than tested (2026-12-09)
date: '2027-01-02T10:56:26Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — remove, do not test: the `Ok(())` after the codex submit loop (the bail moved
  below the loop), `write_cancel_receipt`'s `ok_or_else(String::new)?` (one
  `parent_requests_dir` let-else replaces the pair), `classify_dialog`'s `get(start..)?`
  (`&non_empty[start..]`), and `render_help`'s two-armed `clamp` closure (`truncate` directly).
- **Evidence** — each is unreachable by construction, and each surviving invariant is already
  pinned elsewhere: `CODEX_SUBMIT_ATTEMPTS` is 3 and the non-codex arm returns before the loop ends;
  `parent_requests_dir` answers `None` on exactly the two conditions the removed guards tested;
  `start` comes from `saturating_sub` so it is always `<= len`; and `display::truncate`'s
  zero-budget behaviour is pinned by its own test — the deleted comment asserted the opposite of
  what that function does.
- **Rejected** — a test per region. A test for an impossible input documents a falsehood, and the
  95%-per-file gate is satisfied by the region no longer existing. The claim that each removal is
  behaviour-preserving is carried by the lints and the existing suite, which is why no new test
  accompanies them.
- **Consequence** — the dropped `ok_or_else(String::new)?` would have pushed an EMPTY string into
  `Removed::warnings`, so that one is strictly better gone. The only input whose behaviour differs
  anywhere is `attempts == 0`, which cannot occur, and which now bails instead of silently
  reporting success.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

