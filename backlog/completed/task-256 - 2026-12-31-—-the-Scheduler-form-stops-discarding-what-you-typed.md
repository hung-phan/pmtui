---
id: TASK-256
title: 2026-12-31 — the Scheduler form stops discarding what you typed
status: Done
assignee: []
created_date: '2027-01-02T11:05:16Z'
labels:
  - journal
dependencies: []
ordinal: 256000
workflow_history:
  - at: '2027-01-02T11:05:17Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`ScheduleForm` records its three fields as submitted, and a completion closes the form only when the
tag matches AND the form still holds that text. Closing on the tag alone discarded words that had
never been sent, because the form stays open while a delegated write is out and a person keeps
typing into it. The message composer has required both halves since "a remote send leaves the render
thread"; this form never did. Found and measured by `pmtui-codex`.

THE TEST WAS HARDER THAN THE FIX, and wrong twice before it was right. `press` drains the write
after every keystroke, so the answer landed on the FIRST character of the text meant to arrive after
it — and because `" more"` contains an `e`, the drained-closed form was then REOPENED by the edit
key, leaving the test asserting about a form it had created by accident. `type_raw` types through
`handle_key` with no drain, which is what holds a write in flight across the keystrokes.

Mutation-checked: restoring the tag-only closure fails
`a_far_form_typed_into_after_its_dispatch_keeps_the_later_text`.
<!-- SECTION:FINAL_SUMMARY:END -->
