---
id: DRAFT-2
title: >-
  A local permission dialog hides an open Publish stop from the header and the
  Task board
status: To Do
assignee: []
created_date: '2027-01-02T10:53:54Z'
labels:
  - review-finding
dependencies: []
ordinal: 3000
workflow_history:
  - at: '2027-01-02T10:53:55Z'
    status: To Do
  - at: '2027-01-02T11:37:10Z'
    from: To Do
    status: Draft
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From `docs/review-backlog.md`, "confirmed by measurement, unfixed (2027-01-02, a dialog hides a decision)".

**A local permission dialog hides an open Publish stop from the header and the Task board.**
  - **Claim** — an enabled Standard row with ONE open Publish stop and a live Claude pane showing a
    stable permission dialog keeps the stop, but the header counts no decision and the board lane
    reads Working. The same row with the same stop and a settled quiet prompt counts the decision
    and lands in NeedsYou.
  - **Measured by `pmtui-codex`** against private-tmux probes on merge base `d1364ec` AND on the
    first head of #330: after FOUR dashboard refreshes the row held one stop, the header read
    `needs=0, running=1, idle=0, stuck=0`, and the lane was Working. It PREDATES #330 and survives
    `e6ae5de` unchanged, so it is not that change's doing.
  - **The source path it traced** — `tmux/send_gate.rs:103` classifies a dialog as Busy, which
    reaches `app/refresh.rs:265,286`, and from there `render/status.rs:13` and `app/board.rs:6`.
    A dialog is not WORK, and the pane-input gate is a different question from the posture: the
    gate answers "may I type here?", where a dialog and an unsent draft are both Busy.
  - **Acceptance** — the header counts the outstanding decision and the row stays in Needs You for
    as long as the stop is open, INCLUDING while the pane rejects input. `pmtui-codex`: "No change
    to the pane input gate is needed for that result."
  - **Why it is not in #330** — that change makes an undriven row's WORD follow its pane, which is a
    different defect in the same area, and folding an unmeasured fix for this one into it would put
    two claims behind one review. Raised here so the next reader starts from the probe rather than
    from the theory.
<!-- SECTION:DESCRIPTION:END -->
