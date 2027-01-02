---
id: DRAFT-7
title: >-
  a_real_codex_turn_writes_its_conversation_id bounds the title turn, it does
  not observe
status: To Do
assignee: []
created_date: '2027-01-02T11:06:08Z'
labels:
  - review-finding
dependencies: []
ordinal: 306000
workflow_history:
  - at: '2027-01-02T11:06:09Z'
    status: To Do
  - at: '2027-01-02T11:38:17Z'
    from: To Do
    status: Draft
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From `docs/review-backlog.md`, "confirmed by measurement, unfixed (2026-12-19, the fleet suite's own fixtures)".

**`a_real_codex_turn_writes_its_conversation_id` bounds the title turn, it does not observe
  it.** The gate waits up to `SETTLE` (45s) for a second turn byte and asserts `turns == Some(1)`.
  Demonstrated false green: with the guard disabled and its title arm delayed 60s behind a marker,
  the marker appeared — the title really fired — and the gate PASSED in 50.67s. A run that generates
  no title at all passes for the same reason, and a hook that wrote a foreign id WITHOUT a second
  byte would pass too, because the id assertion reads the FIRST id to appear and never rechecks the
  final sink.
  The fix the review proposed: instrument the gate's own launch to record each raw notification
  after the generated hook runs, identify the real event by the prompt the gate itself sent, wait for
  both distinct notifications, then assert the final sink equals the real thread's id and the count
  is one — so a timeout reports MISSING EVIDENCE instead of passing. The cost is that the gate then
  runs a wrapped hook rather than exactly the production argv, which is the property that makes this
  gate worth having, so the wrapper must add to the real hook and never replace it.
  Not a product defect. It is a gate that grades more leniently than its own comment once claimed,
  and the deterministic cover meanwhile is the unit test firing codex's captured title bytes.
<!-- SECTION:DESCRIPTION:END -->
