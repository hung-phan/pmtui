---
id: decision-156
title: 2026-12-10 — a remote preview slot lives as long as its row is listed
date: '2027-01-02T10:56:52Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — after each SUCCESSFUL listing, the poll thread drops that host's preview slots for
  every session the listing no longer names (`evict_previews`, keyed by `session_name(id, root)`,
  the same key `remote_pane` uses). `forget` drops all of that host's slots. A failed poll evicts
  nothing, because it keeps the rows too.
- **Why** — the backlog row "the preview map never evicts": every `(host, session)` ever selected
  kept its last capture for the life of the process. Small in practice (8-16 KB a capture), but
  it was retention the size bound's reasoning did not assume, and a re-added host showed old text.
- **Rejected** — keeping only the selected row's slot: switching between two rows would then
  refetch and flash "loading" on each switch. The row's other half, handing out `&str` instead
  of cloning the text per call, is not done: `preview` returns from under a mutex, so a borrow
  would mean a guard or an `Arc<str>`, for a copy of a few KB every 500 ms.
- **Evidence** — `a_listing_drops_the_previews_of_sessions_it_no_longer_names` covers the rule;
  `a_poll_evicts_an_unlisted_preview_and_forget_evicts_the_rest` runs a real poll thread against a
  stub ssh and fails with either call removed. A real pmtui against a stub `ssh` kept drawing the
  selected row's preview across three polls, so the eviction key matches the preview's.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

