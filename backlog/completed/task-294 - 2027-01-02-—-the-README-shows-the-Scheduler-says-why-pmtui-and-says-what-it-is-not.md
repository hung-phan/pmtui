---
id: TASK-294
title: >-
  2027-01-02 — the README shows the Scheduler, says why pmtui, and says what it
  is not
status: Done
assignee: []
created_date: '2027-01-02T11:05:55Z'
labels:
  - journal
dependencies: []
ordinal: 294000
workflow_history:
  - at: '2027-01-02T11:05:56Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Asked for by the human: the demo GIF predated the Scheduler, and the README never said how pmtui
differs from anything else.

**The animation** is eight real frames from the UI gallery, which gained a Scheduler visit and two
frames of its own (the list, and the create form with the Agent row stepped off `(default)`). The
gallery now seeds six scheduled tasks, two of them naming an engine and one off.
`scripts/demo-gif.py` joins the frames with Pillow: 1200x699, 25 s, 476 KB, against 748 KB for the
hand-made one it replaces. The next agent can re-make it in two commands.

**Why pmtui** names the three jobs it combines — a session dashboard, delegation to a crew of agents
(what Firstmate does) and unattended work that still asks a person — then spends its length on the
two that are ours: Autopilot asking a decider before it asks you, and sessions reaching each other as
peers through the same pane gate `s` uses.

**What to expect, and what not to** is the honest half, and the human asked for it by name: access
that is ssh's and per machine, tmux only, two engines on your own subscription, a decider that is
advice rather than a safety net, Autopilot costing money while you sleep, a far reply that expires in
an hour unless your dashboard is open, one `pmd` per machine, and a far host's child job that is
visible but not integrable. It links the review backlog rather than summarising it.

THE HUMAN CORRECTED TWO OF THESE ON REVIEW, and both were my framing rather than a fact about the
product. It is NOT beta, so the claim went and the status badge with it — a badge saying beta beside
a text that does not is worse than either. And "no teams, no accounts, no shared state" read as a gap
when it is the mechanism: two people share a fleet by naming each other's hosts in `pmtui.json`,
which is less work than any account system, so it moved up into the why. What stayed in the limits is
the real edge of it — access is ssh's and per machine, with no per-session permission and no record
of who answered what from where.

**`docs/GUIDE.md` now explains the state words**, all twelve of them, because it listed six and the
human hit the gap: they read `fresh` on a session that was not new. `fresh` means the harness has
nothing in flight — no turn, no nap, no open decision — and a Standard session reads it for as long
as you own it, because pmd skips an undriven row's whole tick.
→ `docs/decisions.md`, "the README animation is built from the gallery's own frames".
<!-- SECTION:FINAL_SUMMARY:END -->
