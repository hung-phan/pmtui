---
id: decision-257
title: 2026-12-23 — a failed lookup must not erase the endpoint it could not read
date: '2027-01-02T10:58:54Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `precheck` resolves a row's endpoint through `try_launch_endpoint`, using the registry
it ALREADY HOLDS, and HOLDS the phase when the receipt read fails instead of writing a receipt.

**Evidence.** `pmtui-codex`, on the third pass, checked my claim that both `endpoint_of` wrappers are
safe on a read error and found it false of one. `row_endpoint` also feeds spawn recovery
(`spawn_phases.rs:90` into `recover_row`), an `Attempted` row writes a `Launching` receipt before
probing, `receipt_session` serializes `Unknown` as an EMPTY SOCKET (`spawning.rs:1137`), and
`write_receipt` REPLACES the file. So for a legacy row whose receipt is its only placement evidence,
a failed lookup let recovery put an empty socket over the one record of where the child runs. It
also contradicted the comment at `spawning.rs:1262` saying `Unknown` already means "do not act", and
`parent_requests_dir`'s own doc, which says only a caller that CANNOT ACT on the difference may use
it.

**Why this shape.** `precheck` loads the registry at its top, so `row_endpoint` reloading it was a
second, independent way to answer "nowhere" for a row that is somewhere; passing the registry
already in hand removes that failure mode rather than handling it. The remaining half — the receipt
read itself failing — holds the phase through the existing `wait_for_registry`, exactly as an
unreadable registry already holds it one branch above.

**WHAT IS NOT PROVEN, stated because the test looks like it proves it.** The regression
(`a_failed_endpoint_lookup_leaves_a_legacy_receipt_byte_identical`) pins the OUTCOME and NOT this
hold: mutation-testing shows reverting the hold leaves it green, because the frame-level disposition
check holds an unreadable receipt BEFORE `precheck` looks anything up. Both failure modes the hold
closes are RACES a single-threaded test cannot stage — the registry becoming unreadable between
`precheck`'s load and a second one, or the receipt becoming unreadable between the frame check and
the lookup. The hold is kept as correct by construction, and the test is kept because it guards the
outcome against a future change to the frame check. This is the third test this session that looked
like coverage it did not have; the first two were found by review rather than by me.

**Rejected.** Refusing to write an empty socket inside `write_receipt`. It is the lowest choke point
and would protect every writer, but it turns a pure write into a read-modify-merge for every caller
and test, to fix a caller that should not be asking a question it cannot act on. Also rejected:
leaving it recorded as a backlog row, on the human's standing preference for a fix over a row — the
fix was 20 lines and removed a redundant registry load.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

