---
id: TASK-196
title: 2026-12-23 — two rows closed by deciding not to build them
status: Done
assignee: []
created_date: '2027-01-02T11:04:15Z'
labels:
  - journal
dependencies: []
ordinal: 196000
workflow_history:
  - at: '2027-01-02T11:04:16Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — no behaviour. `docs/review-backlog.md` lost three rows and gained a section.

**The headless-dispatch row is DROPPED on the owner's answer**: "I do not need spawn work to run
with no dashboard open." It moves to a new "dropped by the owner — do not re-derive" section, with
the sizing that an agent refused to start on, so the next reader does not re-derive a port nobody
wants. The honesty half shipped in 2026-12-20 and stays: `spawn --status` still reports a
receipt-less request as `unclaimed` rather than `children: []`.

**The forgeable done-signal row stays recorded, with its bound traced in code rather than reasoned
from.** `Attested::may_prune` is `matches!(self, Attested::ThisLaunchIsGone)`
(`app/spawning.rs:217`) and the harvest passes it straight into the destructive step
(`app/spawn_harvest.rs:189`), so a forged signal publishes a wrong answer and CANNOT delete a
checkout. The layout migration that would fix it properly is large and its payoff is bounded by
exactly that. I checked both line numbers myself instead of transcribing the claim.

**Also closed** — the two rows this branch's commits actually fixed, which the agents left for me:
`a destructive step opens its own connection` (c633bc6) and `a launched row nothing can place
cannot be removed at all` (d838528). And a stale header: the "observed, not yet diagnosed" section
said 17 and held 4. An emptied peer-review section was removed, since a heading with no rows reads
as an open group.

**What it cost** — backlog 10 -> 7.

**Follow-ups** — the done-signal row's own fix is still unbuilt and now says why. The `--forget`
verb remains unbuilt: a supervisor decision named it as the next row, but the owner has twice
questioned its value and a measurement found zero live rows that need it, so it is NOT started on
that recommendation alone.

---
<!-- SECTION:FINAL_SUMMARY:END -->
