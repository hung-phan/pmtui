---
id: TASK-159
title: 2026-12-21 — the broker's host port, written down before any of it is built
status: Done
assignee: []
created_date: '2027-01-02T11:03:38Z'
labels:
  - journal
dependencies: []
ordinal: 159000
workflow_history:
  - at: '2027-01-02T11:03:39Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/superpowers/specs/2026-12-21-broker-host-port.md`, and a pointer from the
backlog row. No code.

**Why** — the human folded the cross-socket handover fix into the broker extraction, because both
touch the same machine, and asked to see the port before any code. PR #202 is a draft: its approach,
the socket on the receipt alone, cannot carry the case it was built for.

**What counting found** — the port is far smaller than the "~45 host call sites" I reported, and
that estimate was mine. Most of those sites call the MACHINE'S OWN methods, which travel with it:
`update_child`, `wait_for_registry`, `prepare_worktree`, `record_worktree`, `land_target_of`,
`attach_action` and `observe_child` live in `spawn_phases.rs`; `adopt_orphaned_rows`, `has_job`,
`is_row`, `live_child_budget` and `note_once` in `spawning.rs`. What is left reduces to four groups,
and ONE of them — naming a row and writing a status line, 12 sites and 24 — is the difference
between a port of twenty methods and a port of four. A dashboard has a status bar; pmd has a log.

**The hazard is one call.** `refresh`, which retiring a row re-enters, which is why the `harvesting`
flag exists. pmd has no `refresh`, so "the rows changed" has to become a return value the host acts
on rather than a callback the machine invokes — doing it the other way is how that flag came to be
needed.

**Evidence** — the call-site counts are grepped, not estimated, and every structural claim about the
launch endpoint was verified in the code after `pmtui-codex` reproduced the lost results on two real
handovers.

**REVISED AFTER pmtui-codex REVIEWED IT, and most of the corrections were mine.** The spec said step
1 pays for itself alone: it does not, and the spec's own step 2 is what stops a wrong probe —
storage cannot. It claimed 24 status assignments where there are 12; I double-counted. It said "a
child killed before readiness", when the DASHBOARD died and the child stayed live, which is the
whole point of the repro. It filed `retire` under row lifecycle, where it removes an expired REQUEST
FILE. And it proposed delegating removal to `session_ops`, which is PRIVATE to the pmtui binary, so
that is a move below both binaries rather than a port.

Counting `self.` calls also has a blind spot a review found: free functions. `reserve_new_session`,
`fresh_standard_argv` and `fresh_launch_bytes` take no receiver and appeared in no count of mine,
yet launch preparation is part of the port.

Two things the spec was missing entirely. ADMISSION: `live_child_budget` reads `App.projects`, the
previous frame's view cache, so moving the method does not move its input — pmd has no such cache,
and after a handover even the new dashboard's view can miss live children on the old socket, so
`MAX_LIVE_CHILDREN` can be exceeded. And ENDPOINT PRECEDENCE: `Pending` is only a reservation, so
from `Attempted` onward a matching `LaunchRecord` wins over a disagreeing receipt, a `Staged`
receipt is not launch evidence, and no evidence means UNKNOWN rather than proof of death.

**Follow-ups** — the lease is exclusion, not eligibility: `take_broker_role` holds the flock for the
process's life, so a dashboard returning after pmd took it cannot reclaim it by appearing. Whether
pmd stays incumbent, yields, or needs opt-in has to be decided before step 6, and the rehearsal is
`A exits → pmd acquires → dashboard B returns`, not only `A → B`.
<!-- SECTION:FINAL_SUMMARY:END -->
