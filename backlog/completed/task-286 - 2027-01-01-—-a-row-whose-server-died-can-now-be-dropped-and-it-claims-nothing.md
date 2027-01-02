---
id: TASK-286
title: 2027-01-01 — a row whose server died can now be dropped, and it claims nothing
status: Done
assignee: []
created_date: '2027-01-02T11:05:47Z'
labels:
  - journal
dependencies: []
ordinal: 286000
workflow_history:
  - at: '2027-01-02T11:05:48Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A user hit this on their own fleet on 2026-12-31: a row recorded a tmux server that had died, its
socket was answered by a later process, and every removal route refused for ever. `session --forget
--yes` drops the row and the registry entry while making no claim about the child — no kill, no
receipt, no prune, no purge — and names what it kept. All three dead-end refusals now point at it,
since a capability nobody is told about closes nothing.

Deliberately NOT a relaxed `--remove`: widening `--launched-on` to a silent socket would make the
destructive path reachable on the strength of silence, which is what two reverted fixes already did
wrong. Its own test caught a parse arm that did not advance the argument index.

The Mac session's review then found that it was a DELAYED KILL: `sweep_orphan_loops` ends every
`pm-*` session with no row, so a forgotten live pane died at the next pmd start — measured with real
panes, against a control. It now refuses while a session of THAT NAME is present on the socket the
sweep would run against — the sweep's own condition, reached only after a first gate on
`reach_for_removal` let every unplaceable endpoint through, including the very row whose `--remove`
refusal recommends this verb. A dead or silent server still passes. The same review found the
instance guard comparing the launch's request id instead of the row's `instance_id`, and three
messages that had lost their line continuations.
→ `docs/decisions.md`, "a row is forgotten without a claim about its child".
<!-- SECTION:FINAL_SUMMARY:END -->
