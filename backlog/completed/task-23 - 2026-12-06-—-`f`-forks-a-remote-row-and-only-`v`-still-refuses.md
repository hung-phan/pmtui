---
id: TASK-23
title: 2026-12-06 — `f` forks a remote row, and only `v` still refuses
status: Done
assignee: []
created_date: '2027-01-02T11:01:21Z'
labels:
  - journal
dependencies: []
ordinal: 23000
workflow_history:
  - at: '2027-01-02T11:01:22Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the second of the two verbs you asked for.

- `pmtui session --fork`, and the dashboard's `f` on a remote row delegates to it.
  `src/bin/pmtui/fork_core.rs` is the shared core — the whole fork, moved out of `App`: the source
  checks, the live-pane read under the source's input lock, the staged child, the launch, the wait
  for the child's own conversation id, the promotion, and the abandon-on-failure cleanup. Eight
  `App` methods went with it.
- The view-level refusal still runs locally first for either machine, so an attached or mid-turn
  source is refused without a round trip.
- `f` is out of the refusal lists in `AGENTS.md` and `docs/SPEC.md`. Only `v` (the decision log)
  remains, by design.

**Why** — you chose implementing `r` and `f` over merging. `f`'s recorded obstacle was "it needs
the spawn broker there", which is true of the spawn surface and not of this one: a spawn request
is claimed by a dashboard's broker, while `pmtui session --fork` does the work itself.

**Evidence** — `tests/integration/session_fork.rs` against real tmux: the source is brought up
through the real `--restart`, the real `--fork` runs, and then the child's row must exist, be
enabled, carry `forked_from`, carry THE CHILD'S OWN conversation id (not the source's), have a
live terminal launched with `--fork-session <source cid>`, and have inherited the goal — while the
source keeps its row, its conversation and its pane. It fails when the promotion uses the source's
id instead of the child's, which is the failure that would put two rows on one conversation. Two
new remote-gate tests cover the delegation and the local refusal. Full suite green: lib 1245, bin
1310, clippy clean.

**Follow-ups** — an independent review of this branch's `r` and `f` work is next; I have not had
one since the dead-pane finding. `v` stays refusing.

---
<!-- SECTION:FINAL_SUMMARY:END -->
