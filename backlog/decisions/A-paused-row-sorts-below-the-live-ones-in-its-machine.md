---
id: decision-14
title: A paused row sorts below the live ones in its machine
date: '2027-01-02T10:54:18Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `row_order`'s keys inside a machine are: needs-attention, then ENABLED, then most
  recently active. The pause test is `enabled`, not `row_wants_you`, so a row paused mid-question
  is not lifted back up.
- **Evidence** — seen on the real fleet after the machine grouping landed: activity alone put a
  session paused a week ago above a live one that last moved a month ago, which reads as a ranking
  of attention while `paused` means nothing is going to move it again. ASKED AND ANSWERED BY THE
  HUMAN rather than decided here: the request was "organize by last active", needs-attention-first
  was already one deviation from that, and a second one is theirs to make. A test pins all three
  tiers and was checked by removing the key.
- **Rejected** — nothing real, and the first draft of this entry claimed otherwise. It said
  "`row_wants_you` for the sink" was rejected; `row_wants_you` IS `enabled && needs_attention`, so
  that is a byte-for-byte duplicate of key 1 and a no-op `then_with`. The pause-authority property
  credited to this key is delivered entirely by key 1's `enabled` conjunct, which the previous entry
  already settled — this key is irrelevant to it. The misattribution was repeated in five places and
  mattered under this repo's own rule: the next reader was told key 2 was load-bearing for pause
  authority and would have left key 1 alone on that basis, which is backwards.
- **THE TIERS DESCRIBE ROOTS, NOT EVERY ROW, and that is a REGRESSION this introduced.**
  `push_descendants` emits a root's children immediately after it with no tier test, so the sink
  places a row's ROOT and the subtree follows. Measured in-repo: a needy child of a PAUSED parent is
  drawn LAST in its machine with this key and second without it — and the previous entry calls the
  attention key "the whole implementation" of "a row a human must act on is never one they must go
  looking for". Reachable today by pausing a coordinator whose children still run, since a pause
  does not cascade. The mirror holds too: a paused child of a live parent is drawn ABOVE running
  rows. `a_paused_parent_drags_its_needy_child_to_the_bottom` pins both so the next reader meets
  them deliberately. ASKED AND ANSWERED: "a child belongs with its parent, and the status bar still
  counts the needy one". So lineage stays the stronger rule and the tiers describe roots — the
  recommendation on the table was to rank a parent by the most urgent session in its subtree, and it
  was declined. The fleet-wide `◐ N need you` in the status bar is what makes such a child findable,
  which is the same safety net the retired `NEEDS YOU` section's count was replaced by. Do not add a
  `row_order` key to change this without new evidence of a human missing a session: it is settled.
- **Consequence** — the order inside a machine now has three tiers rather than two for ROOTS, and
  `docs/SPEC.md` says so. The fleet this was found on cannot demonstrate it: it holds one live
  session, which is needy and therefore first anyway, and nine paused ones that keep their activity
  order among themselves. The unit test is the evidence, not a capture.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

