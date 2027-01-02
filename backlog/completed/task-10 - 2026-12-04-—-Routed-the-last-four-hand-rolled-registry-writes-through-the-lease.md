---
id: TASK-10
title: >-
  2026-12-04 — Routed the last four hand-rolled registry writes through the
  lease
status: Done
assignee: []
created_date: '2027-01-02T11:01:08Z'
labels:
  - journal
dependencies: []
ordinal: 10000
workflow_history:
  - at: '2027-01-02T11:01:09Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `pause_session`, `resume_session`, `remove_project`
(`src/bin/pmtui/app/lifecycle.rs`) and `seed_registry_conversation_id`
(`src/bin/pmtui/app/enter.rs`) now mutate through `Registry::update` instead of
`Registry::load(..).unwrap_or_default()` + `reg.save(..)`.

**Why** — found while designing the `pmtui session` CLI surface: these four were the only
`unwrap_or_default` loads that also SAVED, so each was both a lost update (no write lease) and a
registry-blanking hazard (a corrupt file read as empty, then persisted — losing every OTHER
session rather than the one being acted on). `seed_registry_conversation_id`'s own doc claimed it
"reloads the registry from disk (so a concurrent edit isn't clobbered)", which the missing lease
made untrue. The remaining ~23 `unwrap_or_default` loads are read-only and were left alone.

Each keeps a decide-then-apply split: the refusals need the row's fields and must bail WITHOUT
writing, which `Registry::update`'s closure cannot do, so the decision reads unlocked and only
the mutation runs under the lease. `remove_project` drops the row inside the closure, so a row
another writer added meanwhile is not erased by a stale snapshot.

**Evidence** — `cargo test` 1219 pass / 2 fail and `cargo test --bin pmtui` 1137 pass / 4 fail,
both exactly the pre-existing macOS baselines. Pause's disable-before-kill ordering preserved.

**Follow-ups** — the `pmtui session` CLI verbs themselves are still unbuilt, so the six remote
lifecycle refusals still refuse.
<!-- SECTION:FINAL_SUMMARY:END -->
