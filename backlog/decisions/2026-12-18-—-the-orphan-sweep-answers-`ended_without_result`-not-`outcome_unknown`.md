---
id: decision-180
title: >-
  2026-12-18 — the orphan sweep answers `ended_without_result`, not
  `outcome_unknown`
date: '2027-01-02T10:57:20Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `answer_orphan_receipts` writes `ended_without_result` with `error.code:
  job_failed`, the harvest's own answer for a terminal gone with no result. Supersedes the state
  (not the guards) of "a ready job receipt whose row is gone is answered `outcome_unknown`".
- **Why** — found reading `spawn --help` as an agent would: `outcome_unknown` is not an answer to the
  dispatch form (`spawn_cli::answered`), because it used to mean a TRANSIENT state the harvest
  would replace. The sweep made it final and nothing replaces it, so a coordinator re-asking under
  the request id read `in_progress`, exit 3, for ever — the loop the sweep existed to end. Only
  `--status` had been fixed. Proven through the dispatch path: `outcome_unknown` re-asks as 3,
  `ended_without_result` as 1.
- **Rejected** — making `answered` accept `outcome_unknown` (it would end the wait on the transient
  case too, which the harvest is about to answer properly); a new error code (the harvest's
  `job_failed` already names this case, and `ended_without_result` is in the published tables).

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

