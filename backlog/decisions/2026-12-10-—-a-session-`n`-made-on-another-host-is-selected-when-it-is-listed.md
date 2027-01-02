---
id: decision-150
title: 2026-12-10 — a session `n` made on another host is selected when it is listed
date: '2027-01-02T10:56:45Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `submit_remote_create` stores the new row's `RowKey` in
  `App::select_when_listed`. `refresh` selects it on the first frame that lists it, then forgets
  it. Any selection by the human (`select_project_index`) drops it first. It waits while any
  prompt is open (only `Normal` and `Board` may jump): `submit_answer` reads the selection, so a
  jump under the answer overlay sent the typed answer against a row with no such question (found
  by review).
- **Why** — a local create selects its new row at once, but a far one is not in the list when the
  far host answers. It arrives on a later poll, and the cursor stayed on the row `n` was pressed
  from. That was a follow-up of #117.
- **Rejected** — selecting on the create's answer: the row is not there yet. A time limit on the
  wait: the human's own selection is what ends it, and a late arrival still lands on the session
  they just made.
- **Evidence** — three tests in `tests/remote_create.rs`. The first fails with the assignment
  removed, and the third fails with the prompt guard removed. The real binary ran against a stub-ssh second fleet: an Autopilot create on the far host
  left the cursor on `newproj` and the preview titled `newproj`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

