---
id: decision-254
title: 2026-12-23 — a receipt nobody could read names no server
date: '2027-01-02T10:58:51Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** A launched row whose receipt read FAILS refuses, and says so, instead of being treated
as a row that records nothing.

**Evidence.** `endpoint_of` erases the read error with `.ok().flatten()` (`app/spawning.rs:1235`),
so an unreadable receipt and an absent one both answer `Unknown`. That was harmless while `Unknown`
meant only "refuse". `--launched-on` made it load-bearing in a second way: `Unknown` now also means
"a person may name the server". If the unreadable receipt would have named a DIFFERENT server,
honouring the vouch removes against the person's own while the real child keeps running — the exact
loss the vouch gating was written to prevent. Found by `pmtui-codex`.

**Shape: ONE READ, because two disagreed.** The first version added a sibling predicate,
`receipt_lookup_failed`, and left `endpoint_of` to read the receipt AGAIN. `pmtui-codex` found the
hole on re-review: a valid FOREIGN receipt on read one answers "the read was fine", an I/O error on
read two answers "nothing names a server", and together they admit a local vouch over a record
naming somewhere else — the very outcome the fix was for. Worse, the test could not see it, because
it kept the receipt bad throughout and so only ever exercised read one. That is the failure mode of
a test written from the same assumption as its fix.

`try_endpoint_of` now returns `Result<Endpoint>` from ONE read, and `endpoint_of` is
`try_endpoint_of(..).unwrap_or(Endpoint::Unknown)` for the harvest's two non-destructive callers.
The destructive caller propagates the error. One read answers one question, so the pair cannot
disagree. The refusal deliberately does NOT print the "name it with --launched-on" clause, because a
vouch would not be honoured while the read fails, and inviting one would loop the person.

**Rejected.** Changing `endpoint_of` to return a three-way answer. Three callers, two of them in the
harvest, for a distinction only the destructive one needs.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

