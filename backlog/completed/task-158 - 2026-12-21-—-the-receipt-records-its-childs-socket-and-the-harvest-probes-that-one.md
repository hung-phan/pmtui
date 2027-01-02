---
id: TASK-158
title: >-
  2026-12-21 — the receipt records its child's socket, and the harvest probes
  that one
status: Done
assignee: []
created_date: '2027-01-02T11:03:37Z'
labels:
  - journal
dependencies: []
ordinal: 158000
workflow_history:
  - at: '2027-01-02T11:03:38Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `ReceiptSession.socket` (defaulted), filled at all three receipt-writing sites;
`Driver::socket()` with a `None` default so fakes need no change; `App::driver_for_socket`, an
injected factory on the `SpawnBroker::now_ms` pattern; and `alive_on_recorded_socket` in
`spawn_harvest.rs`, consulted by both the retirement arm and the cancel arm.

**Why** — the fix the human chose for the handover bug. A tmux server outlives the dashboard that
started it, so the next holder of the broker lease asks its own socket about a child still running
on the previous one, and `is_alive` answers `Ok(false)` rather than failing. The cancel arm then
wrote `cancelled` over a running job and discarded the result that job went on to write.

**Evidence** — four unit tests, each mutation-verified against the one thing it binds: dropping
either arm's guard reddens its own case, and removing the empty-socket fallback reddens the
older-build case. One of the four is the RETIREMENT arm, which a previous review caught me claiming
to cover with nothing but cancel tests. Real session: `tests/integration/spawn.rs` already asserted
the receipt's `tmux_session` end to end with a real dashboard and a real child, so the socket
assertion went beside it — 11 spawn integration tests pass over real tmux. 1700 bin tests, clippy
clean, repo contract ok.

**Deliberately lazy** — the recorded socket is read only after this dashboard's own probe says dead,
because a session that answers alive is on this socket by definition. The previous attempt's eager
shape cost a per-row read on every 500 ms frame on the UI thread, which a review measured.

**Follow-ups** — the lease is still keyed on the registry alone, so the broker role still hands
over; this makes the handover safe rather than preventing it. (3), the broker extraction, is next
and still owes the human one host port before any code.
<!-- SECTION:FINAL_SUMMARY:END -->
