---
id: TASK-295
title: 2027-01-02 — the quiet state reads idle instead of fresh
status: Done
assignee: []
created_date: '2027-01-02T11:05:56Z'
labels:
  - journal
dependencies: []
ordinal: 295000
workflow_history:
  - at: '2027-01-02T11:05:57Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The human asked what `fresh` meant, said the session it was on was not fresh, and then chose: *"idle
make sense btw, i don't know what fresh mean"*.

The drawn word is now `idle`, through a new `display::posture_word` in front of the one render-path
caller of `Posture::label`. The wire word is still `fresh`: `SessionSummary::state` is untouched, so
`--json`, a remote listing and `Posture::from_label` keep the spelling every shipped build parses. An
older dashboard reading a newer host would otherwise fall back to `UNKNOWN_POSTURE`, which is
`Running`, and draw a quiet far row as busy.

The session listing's human line goes through the same mapper, so the two human surfaces cannot
drift. Four tests, two of them mutation-checked; removing the mapper's arm kills both of the
dashboard's and the listing's.

`docs/SPEC.md` now states the two spellings in MUST form, `docs/GUIDE.md` explains which surface uses
which, and the `pmtui-message` skill tells an agent that `idle` and `fresh` are one state and to
branch on `needs_you`.
→ `docs/decisions.md`, "fresh draws as idle, and travels as fresh".
<!-- SECTION:FINAL_SUMMARY:END -->
