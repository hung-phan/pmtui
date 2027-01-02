---
id: TASK-278
title: 2027-01-01 — the dial test trusted a sort order it does not set
status: Done
assignee: []
created_date: '2027-01-02T11:05:39Z'
labels:
  - journal
dependencies: []
ordinal: 278000
workflow_history:
  - at: '2027-01-02T11:05:40Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`row_order`'s tiebreak below host, needs-you and enabled is `Reverse(last_activity)` — newest active
first — and the label only breaks a tie below that. So the dial test's comment, which claimed
`a-loop` "sorts FIRST at every posture rank", was false, and the one CI failure where `m` landed on
`z-ctl` (2s) instead of `a-loop` (19s) was the product behaving correctly.

`pmtui_fixture::select_row` now puts the selection on a named row by walking from the top and
reading the PREVIEW TITLE — the only on-screen statement of the selection that does not depend on
where the `▸` is drawn. Verified both ways on real tmux: passes at 73.9s with `"a-loop"`, and fails
with "`m` should turn autopilot ON for a-loop" when the same call is pointed at `"z-ctl"`. A passing
run alone would not have shown the helper was load-bearing.
<!-- SECTION:FINAL_SUMMARY:END -->
