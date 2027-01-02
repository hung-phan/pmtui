---
id: TASK-80
title: 2026-12-09 — the hard floor stays ASCII, decided rather than carried
status: Done
assignee: []
created_date: '2027-01-02T11:02:18Z'
labels:
  - journal
dependencies: []
ordinal: 80000
workflow_history:
  - at: '2027-01-02T11:02:19Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — no code. A `docs/decisions.md` entry answers the open NFKC question with a NO,
and its backlog row is deleted.

**Why** — the row asked whether to fold homoglyph and full-width spellings so the floor could catch
them. The answer is no, and carrying the question was costing more than settling it. `classify_dialog`
reads a PANE CAPTURE, so the text is drawn by the agent's own harness or by a tool it ran — an agent
that wanted to avoid the floor would phrase the question without the marker, which is far cheaper
than a homoglyph. The floor's own module doc states its posture: over-triggering costs one
escalation to a human, which is the direction it is meant to fail in. It is a heuristic net for
honest text, not an access control.

**And a miss is not an approval**, which is what makes the answer comfortable: it degrades to the
read-only decider, whose verdict is an INDEX into the harness's own options, which rejects
supervisor-authored control bytes and returns `Err(Refusal)` on any failure. The cost of a missed
marker is "an LLM saw it first", not "it was approved".

**Evidence** — checked rather than assumed: the crate carries `unicode-segmentation` and
`unicode-width` and NO normalization crate, so NFKC would be a new dependency bought for a threat
this design does not have. `advise::` suites green; the change is docs only.

**Follow-ups** — 8 rows. Stripping invisible characters was a different case and was done
separately: those hide an ASCII marker from an ASCII list in text a human cannot see.

---
<!-- SECTION:FINAL_SUMMARY:END -->
