---
id: DRAFT-6
title: >-
  A far host's child job is visible but NOT integrable. The seeing half is FIXED
  by #147
status: To Do
assignee: []
created_date: '2027-01-02T11:06:07Z'
labels:
  - review-finding
dependencies: []
ordinal: 305000
workflow_history:
  - at: '2027-01-02T11:06:07Z'
    status: To Do
  - at: '2027-01-02T11:38:11Z'
    from: To Do
    status: Draft
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From `docs/review-backlog.md`, "confirmed by dogfooding, unfixed (2026-12-18, conductor integration)".

**A far host's child job is visible but NOT integrable.** The seeing half is FIXED by #147
  (`5e7a512`): `pmtui session --jobs` is a new read verb — the one verb on that surface that LISTS a
  job row where every other refuses one — and the fleet poll calls it after a successful listing,
  deliberately NOT from `fetch_document`, so a job never becomes addressable to `message --to`.
  WHAT STILL STANDS: `--jobs` carries no `job_branch` and no `job_commit`, so a far child's commit
  cannot be cherry-picked and `a` on one refuses, naming its host. That is stated as a limit in
  `docs/INTERFACES.md` and in #147's body, not as an omission. Carrying them needs its own reader
  bound (they cross a host, so a write-time bound is not a control) and an apply that runs on the
  FAR host, since the commit is in that host's repository and `a` cherry-picks onto the human's own
  checkout. Do NOT close this row by carrying the two fields without that apply: the row would then
  name a branch the human still cannot use.
<!-- SECTION:DESCRIPTION:END -->
