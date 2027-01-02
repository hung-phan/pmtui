---
id: TASK-170
title: 2026-12-22 — the server behind the address
status: Done
assignee: []
created_date: '2027-01-02T11:03:49Z'
labels:
  - journal
dependencies: []
ordinal: 170000
workflow_history:
  - at: '2027-01-02T11:03:50Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `Driver::observe_server` (additive, conservative default), `LaunchRecord.server`,
`Attested` and `attest` in broker policy, the identity captured by `new-session -P -F` and written
with the `Started` transition, and the harvest comparing it instead of trusting whoever answers at an
address. 27 struct-literal sites gained the new field.

**Why now** — `pmtui-codex`'s fourth case, which it also reproduced against `9fb87d1` from a git
archive so we know it predates the `Liveness` work: a new tmux server at a relocated socket's former
path truthfully reports the child absent while the original still holds its pane with a viewer
attached, and the broker deleted that checkout.

**What was measured** — on real 3.6a servers, in the integration suite: a live server names itself and
finds its session; a session created LATER reports the same pair, which is what makes it an
incarnation rather than a session fact; an emptied server still names itself where a per-row format
carries nothing; and a replacement at the same address answers just as truthfully under a different
identity. Then three mutations on the comparison, each killing exactly one named test — and a FOURTH
that killed nothing, which is the finding: making two unknowns compare equal broke no test, so the
rule `pmtui-codex` stated before I wrote the code had nothing holding it. There is a test now.

**And what the review found in the fix itself** — `pmtui-codex` read the diff and found three
defects, each real. The worst was not a wrong delete but a FALSE FINAL ANSWER: asking twice let a
replacement server's absence skip the completion requirement and publish `ended_without_result` for a
child held before it emitted anything. The second was mine to see and I did not: the kept-row note
told the operator to press `d`, and it followed that instruction and deleted the live job's checkout
through `session --remove --yes`. The third was that the cancel never consulted the identity at all.
It also found the parser accepting `ID:garbage:value` — the same line a mutation of mine had reached
minutes earlier, where the dangerous shape is `ID:1234:` from a tmux that does not populate
`start_time`, because that compares equal to itself and attests on a pid alone.

**Follow-ups** — removal still compares socket names and ignores a failed terminate; an
artifact-preserving forget verb does not exist; chat children record no identity though `d`, `remove`
and restart reach their terminals; and binding a destructive step to the answering connection is
unbuilt. All four are `docs/review-backlog.md` rows, and none of them is claimed as done.
<!-- SECTION:FINAL_SUMMARY:END -->
