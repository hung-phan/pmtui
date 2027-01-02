---
id: TASK-54
title: 2026-12-08 — the preview test stops racing the fetch it is seeding over
status: Done
assignee: []
created_date: '2027-01-02T11:01:52Z'
labels:
  - journal
dependencies: []
ordinal: 54000
workflow_history:
  - at: '2027-01-02T11:01:53Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `a_remote_rows_preview_shows_the_far_pane` now WAITS for the background preview
capture to answer before it seeds, through a new `RemoteFleet::preview_answered_for_test`.

**Why** — it failed 5 out of 5 runs on a Linux devbox and passed on macOS. The first draw STARTS a
background capture against the stub ssh, and whichever of that and `seed_preview_for_test` writes
last wins; seeding immediately passed only while the fetch was still in flight. On a fast machine
it is not, so the stub's own JSON echo was drawn and the assertion read it instead of the seed.
`app.preview_capture.borrow_mut().take()` drops the CACHE KEY, which forces a redraw but does not
stop a value that has already landed.

**This is the same race `remote_app` already removed the poll thread for** — its own comment says
"seeded as well as polled was not a belt-and-braces measure but a RACE". The preview fetch is the
second writer nobody had accounted for.

**Evidence** — on the devbox, 0 of 5 runs passed before the change and 5 of 5 after. The fix is an
ordering, not a sleep: once the slot has answered, the seed cannot be overwritten, because a fresh
slot starts no second fetch inside `PREVIEW_TTL`.

**Why it matters beyond one test** — it is what blocked `coverage_test.sh` on Linux: the suite
aborts before the per-file report, so the gate could not be read on the one platform whose numbers
match CI's. Found by the devbox session, which measured it independently.
<!-- SECTION:FINAL_SUMMARY:END -->
