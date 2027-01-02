---
id: decision-221
title: 2026-12-22 — a refusal names every loss it prevents, and leads with the id
date: '2027-01-02T10:58:10Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** The unplaceable-row refusal in `reach_for_removal` now reads "`<id>` was not changed:
nothing records which tmux server it ran on, so removing it here could end an unrelated terminal,
delete its log, state and any clean checkout, and answer its parent as cancelled here." It names
three losses where it named one, hedges the one it overstated, and leads with the id.

**Evidence.** An independent audit, briefed with the call path and NOT with a conclusion, derived
what removal destroys and compared it to the sentence. Three findings, each verified afterwards:

- **It overclaimed the checkout.** `worktree::prune` is `git worktree remove`, which REFUSES a dirty
  tree, and `drop_row` then sets `state_kept` so the purge is skipped as well — pinned by
  `removing_a_job_with_uncommitted_work_keeps_its_worktree_and_state`. So "would delete a checkout
  that may still be in use" is true only of a CLEAN one, which is the counter-intuitive trigger, and
  the measured disaster was indeed a clean worktree. A row with no `branch`/`base_commit` has no
  managed checkout at all.
- **It omitted the purge.** The session state subtree — `job.log`, `checkpoint.json`,
  `needs-you.json`, `state.json`, `config.json` — goes whenever the prune does not fail. For a row
  with no recorded worktree that is the ONLY destruction, and the sentence mentioned none of it.
- **It omitted the false receipt.** Removal answers the parent `cancelled`, naming THIS server, about
  a child that may be alive elsewhere. `Cancelled` is `is_job_terminal`, so the harvest then treats
  that row as already answered: the wrong answer is durable. The `Reach` enum's own doc comment
  names this; the human-facing sentence did not.

**And it was never read.** This lands in `self.status`, which truncates, so at 80 columns a person
saw "nothing records which tmux server alpha was launched on. Ending a ter" and reached no
consequence at all. Leading with the id fixes that and also lets `lead_with_name` substitute the
display name, which it could not do while the id sat mid-sentence — the function requires the id as
a PREFIX.

**Alternative rejected.** Leave the wording and build the forget verb instead, which is what the
previous entry pointed at. Rejected for now because that verb is not buildable
(→ "forget a row without deleting its work", whose spec is marked NOT BUILDABLE behind five open
gates), and a person hitting this dead end today deserves to know what the refusal is protecting.

**Consequence a later change must respect.** This does not change what removal does, and it does not
reopen → "An unplaceable launched row is REFUSED, and that leaves a dead end on purpose", which
still holds. The three losses are INDEPENDENT: the audit established that avoiding the kill does
nothing for the files and keeping the files does nothing about the kill, so a forget verb that only
skips `terminate` would still publish the receipt and purge the state. Any verb that clears this row
must answer all three.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

