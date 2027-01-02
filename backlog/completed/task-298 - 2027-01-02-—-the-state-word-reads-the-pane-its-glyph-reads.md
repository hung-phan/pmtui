---
id: TASK-298
title: 2027-01-02 — the state word reads the pane its glyph reads
status: Done
assignee: []
created_date: '2027-01-02T11:05:59Z'
labels:
  - journal
dependencies: []
ordinal: 298000
workflow_history:
  - at: '2027-01-02T11:06:00Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Two reports from the human on v0.5.11: a session taken off Autopilot still read `monitoring`, and a
working session read `idle` beside a CORRECT glyph. One cause — `status_category` buckets an undriven
row on the pane and the word came from the frozen ledger.

`refresh`'s override now uses the same reading the glyph does, where `None` means "live, not yet
confirmed idle". `view::agent_loop` reconciles a ledger park against the agent's marker: absent means
stale, `monitoring` survives, `working` does not, and an UNREADABLE marker keeps the posture.

A FIRST ATTEMPT WAS REVERTED, not patched. `pmtui-codex` measured three regressions in it against
private-tmux probes: it shared one pane predicate with the session listing, where `None` means the
opposite and a quiet row with an open Publish stop crossed as `working, needs_you: false`; it read
`!session_live` as death, which `AGENTS.md` forbids; and it demoted on any `parse_report` error,
including malformed JSON. Three copies of a rule turned out not to be one rule.

A FOURTH error came back in the fix for the third: `Path::exists()` is `false` for any metadata
error, so a self-referential marker read as absent. Absence now needs `symlink_metadata` and
`NotFound`. The same mistake twice in one change, once for a read and once for a stat.

Ten tests, every half mutation-checked. Verified on the real fleet: the two rows with no marker moved
to `idle`, and the two whose markers say monitoring kept it.

`pmtui-codex` also filed a standalone report, now in `docs/review-backlog.md`: a live permission
dialog hides an open Publish stop from the header and the Task board. It predates this change and
survives it, so it is not folded in.
→ `docs/decisions.md`, "the word follows the pane the glyph follows".
<!-- SECTION:FINAL_SUMMARY:END -->
