---
id: TASK-197
title: 2026-12-23 — the peer review found three defects in the fix itself
status: Done
assignee: []
created_date: '2027-01-02T11:04:16Z'
labels:
  - journal
dependencies: []
ordinal: 197000
workflow_history:
  - at: '2027-01-02T11:04:17Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `pmtui-codex` reviewed the merged branch, which is the one thing neither agent
could review: the two fixes landed in the same function and each agent only ever saw its own half.
It cleared the interaction I was most worried about — no cross-wiring of a vouch to a foreign
incarnation on the production CLI, traced through `session_ops.rs:931-969` and `real.rs:1099-1108`,
and no tmux command delimiter in the accepted alphabets. Then it found three real defects in the new
code, all fixed here.

1. **`classify_bound_kill` read every non-`KILLED` reply after `BOUND` as absence.** `BOUND` proves
   who answered, not that the session was gone, and `AlreadyGone` satisfies `kill_is_settled`, so an
   ambiguous reply could have deleted files. It now requires `can't find session` AND the session's
   name, which is what the UNBOUND path has required since `real.rs:1049`. Binding the kill was
   meant to add evidence, not license a weaker reading of it.
2. **The reviewed target and the killed target could differ.** The caller's name comes from an
   earlier registry snapshot; the attestation uses the row reloaded inside `remove`. An id reused
   with a different root between the reads clears one session and kills another, on the same server.
   `remove` now refuses on that mismatch — which SPEC already required and a code comment denied.
3. **An unreadable receipt was indistinguishable from an absent one.** `--launched-on` made that
   difference load-bearing, because `Unknown` now also means "a person may name the server". A failed
   read refuses, and does not invite a vouch it would not honour.

**What it cost** — four test fixtures were hand-writing session names that disagreed with their own
rows, which is how defect 2's assumption survived; they now ask the registry, as the CLI does. Four
new tests, each mutation-verified: reverting its fix fails exactly it.

**AND THEN ALL FIVE WERE FIXED, not two of them.** I first recorded codex's remaining two findings
as backlog rows. The human challenged that — "why don't you fix the issue but increase the backlog" —
and the challenge was right, because I had taken each row's stated "fix shape" as the only option:

4. **A driver reporting no socket skipped the identity attestation entirely** and handed back an
   unbound kill for a row that records an incarnation. Unreachable today, since `session_cli.rs`
   always passes a socket — which is the kind of claim that rots, because the guard would vanish
   silently the first time a destructive path met such a driver. Comparing sockets needs `ours`;
   proving an incarnation does not. One `Option` and a guard clause.
5. **A proved absence was still followed by a kill.** The row named the large fix — a
   session-instance stamp the row does not record — so I deferred it. The SMALL fix is better than
   both: if the launch's own server already proved the pane gone, issue no kill. That removes the
   window instead of narrowing it, and deletes code. `Reach::AlreadyEnded` carries it.

Neither had a test pinning the old behaviour, which is why nothing failed when I changed them; both
now have one, each mutation-verified against its own fix.

**What it cost** — backlog 7 -> 9 -> 7. The lesson is the one the earlier batch already recorded in
a different form: a row's own "Fix" line is a suggestion, not a bound. Two of these were cheaper than
the row claimed, and one was a simplification.

**What I got wrong** — I had the integrated tree fully green, including coverage, and was ready to
push. Three defects in my own new code were still in it, and the gates did not see any of them. The
review did.

---
<!-- SECTION:FINAL_SUMMARY:END -->
