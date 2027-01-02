---
id: TASK-55
title: 2026-12-08 — a stale host stops claiming its sessions are working
status: Done
assignee: []
created_date: '2027-01-02T11:01:53Z'
labels:
  - journal
dependencies: []
ordinal: 55000
workflow_history:
  - at: '2027-01-02T11:01:54Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `refresh` drops a remote row's `agent_working` to `None` when its
`HostSnapshot::is_stale`.

**Why** — the exposure review found in the green-status fix, and the reason it needed its own
change. A failed poll KEEPS the previous sessions by design, and `refresh` rebuilds a remote view
from them every tick, so a host that fell unreachable while a session was mid-turn kept its loud
glyph for the entire outage — qualified only by the `stale` chip, which a narrow terminal truncates
first. Before the green-status fix a remote Standard row could not be green at all, so this was new
exposure that fix created.

**`None`, not `false`.** Not known is neither idle nor dead, and `session_live` keeps its safe-side
seed, so a stale host's rows are not called offline — the same distinction the four "silence is not
death" guards rest on. The boundary is `STALE_AFTER`, so a kept answer is trusted for exactly as
long as the status line has not yet said `stale`.

**Evidence** — `a_stale_host_stops_claiming_its_rows_are_working` asserts the fresh answer FIRST, so
it proves the staleness is what changes the verdict rather than the seed, and it checks the row is
still live. Checked by reverting the guard alone. `mark_stale_for_test` exists because seeding
cannot produce this state: `seed_for_test` stamps `now`, while an outage shows fresh-looking rows
with an OLD `fetched`.

**Also repaired** — a doc comment in the same arm that an earlier edit of mine had left garbled
mid-sentence ("its `live` needs the far side's socket, which / side and so is `false`").
<!-- SECTION:FINAL_SUMMARY:END -->
