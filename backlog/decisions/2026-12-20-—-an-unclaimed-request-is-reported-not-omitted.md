---
id: decision-206
title: 2026-12-20 — an unclaimed request is reported, not omitted
date: '2027-01-02T10:57:51Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `spawn --status` lists a request that has NO receipt, as `ReceiptState::Unclaimed`.
  That is the one state no receipt file ever carries.
- **Why** — only a pmtui dashboard takes the broker lease, so on a host whose dashboard is closed a
  request sits in `spawn-requests/` and nothing starts it. The listing enumerated RECEIPT ids alone
  (`spawn_status.rs`), and an unclaimed request has no receipt, so it answered `children: []` —
  which a parent reads as "you never asked", not as "nothing is running it". Measured on a real
  fleet: two requests waited while `--status` said nothing, traced independently by the laptop
  session.
- **Why in `ReceiptState` and not a second document key** — the `--status` document's contract is
  that a parent's parse never branches on shape, and the shipped skill tells an agent to branch on
  `state`. A separate `unclaimed: []` array would leave every reader already in the wild seeing
  `children: []` and needing to learn a second key.
- **Not the broker** — this does NOT make pmd claim requests. That remains filed and large: the
  broker is a non-blocking state machine on the dashboard's event-loop thread, so moving it means
  extracting it, and a copy will drift. This change makes the gap VISIBLE rather than silent, which
  is worth more precisely because the real fix is not small.
- **AND NO RECEIPT FILE MAY CARRY IT, enforced in `read_receipt`** — putting the state in the enum
  also made it DESERIALIZABLE, and a review measured what that costs: `proves_staged` reads any
  state that is not `claimed` as proof a row was already staged, so a receipt saying "nothing picked
  this up" made the broker refuse its request PERMANENTLY with "its staged row was removed before
  its launch". `read_receipt` now refuses such a file as unreadable, which is exactly what it was
  before the state existed, so the broker claims and launches as it always did.
  THE COMPILER DID NOT FIND THAT ONE. The first version of this entry credited the exhaustive
  matches with naming every reader; they named three (`status_word`, `exit_code`, `state_name`).
  Five more absorbed the variant silently — `is_final` and `is_job_terminal` (`matches!`),
  `answered` (`other =>`), `job_state_word` (`_ =>`) and `proves_staged` (`!=`) — and the last was
  wrong. An exhaustive match is a list of the readers that MATCH, not of the readers that READ.
- **The unclaimed entries are collected FIRST** — receipts are tombstones that are never removed and
  `list_receipt_ids` caps at `MAX_RECEIPTS_LISTED` by lexicographic id, so taking receipts first and
  leaving requests the remainder meant that past 256 receipts a waiting request never appeared
  again: the same silence with noise on top, on exactly the long-lived projects most likely to leave
  one unclaimed. An unclaimed request is news; a tombstone is history.
- **A receipt that EXISTS but cannot be read is still a receipt** — the de-duplication tests the
  file's presence, not the parsed set. Testing the parsed set reported an oversized, truncated or
  EACCES receipt as `unclaimed`, which is a positive claim that nothing picked the request up, and
  the skill turns that into "tell the human no dashboard is running" beside a child that may be
  running.
- **Consequence** — the dispatch form groups `Unclaimed` with `Queued` (exit 3, printed `queued`),
  because a receipt it just wrote can never hold the state and the two must not answer differently.
  `status_word` says "not picked up yet", never "starting", because nothing started it.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

