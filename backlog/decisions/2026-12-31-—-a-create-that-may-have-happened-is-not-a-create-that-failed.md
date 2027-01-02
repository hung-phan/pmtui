---
id: decision-315
title: 2026-12-31 — a create that may have happened is not a create that failed
date: '2027-01-02T11:00:10Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen.** `submit_remote_create` runs through `fleet::run_delegated_write`, and its three answer
classes get three different endings. Nothing ran (`Unreached` without `after_spawn`): the form comes
back for another try. The link died (`Answer::ssh_itself_failed`, 255 or a signal): the form comes
back, but the words say the session may already exist. The command RAN and its answer was lost
(`after_spawn`): the form does NOT come back, and the human is told to read the far list.

**Evidence.** It used `run_delegated`, which is `run_delegated_write` with `.map_err(|e| e.why)` —
it throws `after_spawn` away. So a lost answer read as "could not reach {label}", which says nothing
happened, over a create that had already run. `fleet.rs` states the rule this breaks: "a dropped
link leaves the far write's fate unknown rather than undone", and names a write as what needs the
separation. A create is the least idempotent verb in the product: `create_core` reserves a FRESH ID
per call, and the wire carries no client-minted token (`RemoteHost::create_argv` sends the spec
alone), so a second attempt cannot be recognised as a retry of the first by anything.

A second case shared the fault: exit 0 whose stdout held no parsable document fell to
`no_document_reason`, which said "needs a pmtui update" AND handed the form back. Exit 0 is the
contract, so that far build created the session; the form invited a duplicate over it. It now closes
with "created the session, but did not say which", and selects nothing, because no id was read.

**Alternative rejected.** Keeping the form on every outcome, as every other remote refusal does. It
is right for the two cases where the far side provably did not write, and wrong for the one where it
provably started: there the next keypress is a second session. Found by `pmtui-codex` on review of
the dispatch design, before the dispatch was written.

**Consequence.** 255 keeps the form deliberately, because 255 is usually a host that is simply down
and losing a filled-in form to that is the common cost; only a PROVEN post-spawn loss takes it away.
A future create slot must preserve this split — the gate is one create in flight, not idempotency
after an unknown answer.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

