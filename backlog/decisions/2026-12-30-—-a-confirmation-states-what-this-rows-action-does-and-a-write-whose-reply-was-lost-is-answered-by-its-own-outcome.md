---
id: decision-287
title: >-
  2026-12-30 — a confirmation states what this row's action does, and a write
  whose reply was lost is answered by its own outcome
date: '2027-01-02T10:59:33Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** two messages that told a human something untrue about their own action.

1. The remove confirmation takes a `live` argument, read from the current frame by `RowKey`
   (`confirm_row_is_live`), and says "No agent is running, so nothing is stopped." when there is no
   agent. Both arms still name what is deleted.
2. `schedule --edit` builds the entry the caller MEANT to write from its own `--expect` plus its own
   overrides, and answers `Applied::Already` when that is already on disk — checked BEFORE the stale
   comparison.

**Evidence:** (1) `render/confirm.rs` drew "The agent is still live — this kills its tmux session."
for every `Confirmable::Remove`, with no liveness read anywhere, and its own doc comment said it was
"only shown for a still-live session". NO TEST ASSERTED EITHER LINE — the dialog's one warning was
unchecked — which is why it survived being wrong. This is the SAME defect the `driven` argument
already fixed in the restart arm, where the dialog promised "Stops pmd … restarts pmd" over an action
that does not touch pmd.

(2) measured by a far host cutting ssh on a real fleet: the edit had landed, and repeating it
answered "has changed since you read it; read it again and repeat the change" — true, safe, and
blaming another writer for the caller's own write. `--expect` is for catching a LOST UPDATE, and
"what I asked for is already there" is not one. Building `next` from the expectation rather than from
the on-disk entry is what makes the comparison mean that: applying the overrides to somebody else's
row would compare against an entry the caller never asked for.

**Alternative rejected:** giving `--delete` the same treatment. A retried delete finds the entry
ABSENT, and absence cannot tell this caller's landed delete from an id that never existed, so
answering `Already` would make a typo read as success. Edit has positive evidence — the row on disk
matches exactly what was asked for — and delete has only silence. This repo already holds that line
elsewhere: "silence is not death", and a failed read is never an answer about absence.

**Consequence:** a coincidence — another writer making exactly the change this caller wanted — now
answers `Already` too. That is correct rather than tolerated: nothing is clobbered, because nothing
is written. `a_stale_edit_is_refused_and_writes_nothing` still refuses, because its second caller
asks for a DIFFERENT result on top of a stale read, which is a real lost update.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

