---
id: TASK-60
title: 2026-12-08 — two flaky fleet tests, found by a release going red
status: Done
assignee: []
created_date: '2027-01-02T11:01:58Z'
labels:
  - journal
dependencies: []
ordinal: 60000
workflow_history:
  - at: '2027-01-02T11:01:59Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/remote/tests/fleet.rs` only: the poll liveness test waits 30s instead of
2s, and the ack test retries its positive leg. No production code.

**Why** — the `tests` job failed on the v0.3.9 release commit, whose tree is identical to the
branch commit that had passed minutes before. Same tree, opposite results, so neither the bump nor
the code was at fault. Two separate flakes came out of it: a 2s deadline for a thread that must be
scheduled, forked and exec'd, and an assertion on a bool that cannot tell a far-side refusal from a
local spawn failure.

**Evidence** — the failing test came from the job log, which needs
`gh api .../logs --allow-escape-sequences`: `gh` refuses a log containing escape sequences and three
earlier fetches returned nothing at all. CI attempt 2 on the same commit was fully green, which is
what confirmed the flake. Locally, 25 loops of the module at 16 threads reproduced a DIFFERENT one
of the two, which is how the second was found.

**What was wrong in my own reasoning, recorded on purpose** — I proposed `ETXTBSY` and found no
evidence for it in 25 loops; and I reported re-running the failed job when the re-run had been
REFUSED because another job in the run was still live.

**Follow-ups** — `ack_outbox`'s conflated bool is unchanged: the caller genuinely does not care
why, and giving it a reason would ripple into the poll thread for no benefit the dashboard can use.

---
<!-- SECTION:FINAL_SUMMARY:END -->
