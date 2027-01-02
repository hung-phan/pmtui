---
superseded_by: decision-166
updated_date: '2027-01-02T11:35:21Z'
id: decision-163
title: 2026-12-17 — the child listing carries what the child produced
date: '2027-01-02T10:57:00Z'
status: superseded
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `spawn --status` projects the receipt's `kind` and its whole `work` block
  (`branch`, `commit`, `touched`, `touched_total`, `uncommitted`) alongside the summary, as `null`
  rather than as an absent key. The coordinator skill's `done` arm reads `work.branch` from that
  listing, and `pmtui-spawn`'s `done` arm compares `work.touched` with the ownership the Message
  named, reporting a stray path to the human instead of reporting the part finished.
- **Why** — the skill contradicted the surface. `skills/agent-manager-coordinator/SKILL.md` step 1
  prescribes exactly one call, `spawn --status --json`, and step 2 then ordered "Name its branch as
  ready for the human". `ChildStatus` projected only `request_id`, `id`, `title`, `state`,
  `summary`, `updated_at`, so the branch reached a parent ONLY by re-running the DISPATCH form
  under the same request id. A coordinator that followed its own skill reported "branch ready" and
  could not say which branch.
- **Rejected** — refusing a `done` that carries no commit, which is the shape KiroCrew's
  `done_without_evidence` guard takes (`work_ledger_worker.py:229-245`). Theirs refuses at WRITE
  time a claim the worker makes; ours is OBSERVED from git by the dashboard, and is legitimately
  empty for read-only work and outside a repository, so the same refusal would reject honest work.
  The listing reports; it does not rule.
- **Rejected** — `skip_serializing_if` on `work`. Every other optional field in this document
  (`id`, `title`, `summary`) emits `null`, and the document's own contract is that a parent's parse
  never branches on shape.
- **Evidence** — `status_carries_the_kind_and_the_work_the_dashboard_observed` fails on a revert of
  either the projection or the plain line. The skill assertions in `src/skills/tests/spawn.rs` and
  `src/skills/tests/coordinator.rs` fail on a revert of the prose.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

