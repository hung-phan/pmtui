---
id: decision-319
title: >-
  2026-12-31 — six findings from one adversarial review, and two of my own rules
  reversed
date: '2027-01-02T11:00:15Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
`pmtui-codex` attacked the far-write model at `f2c50b2` with five scratch probes against a real
target CLI and registry. Six findings, every one reproduced here before anything was changed. Four
were in work landed the same day.

**1. A removal that captured no token removed a REPLACEMENT.** `lifecycle.rs` refused an
unidentifiable removal only when `row_carries_an_instance` said the row has a token NOW — read, for
a far row, from the board's SNAPSHOT. A cache saying "no token" is also what it says about a row
whose replacement it has not polled yet, so with a fresh tokenized `alpha` owning the address and
the captured token absent, the replacement was removed and `remaining=0`.
`remote_instance_id`'s own doc already stated the rule: `None` is a real answer and never a reason to
proceed unguarded. **Fixed REMOTE-ONLY.** A local row's check reads the registry, which is current,
so an unstamped local row still closes — refusing unconditionally broke 23 tests, including
`removing_a_row_that_carries_no_instance_still_works`, and they were right to fail.

**2. A removal retired a draft typed AFTER it was sent.** `RowKey` is an ADDRESS and a replacement
takes the same one, so clearing by key deleted prose a human typed for the row that arrived next.
The slot now carries the draft TEXT it was dispatched with, which is the rule the message composer
and the Scheduler form already use; a tag cannot help, because the slot's tag belongs to the removal
either way.

**3. One far session did NOT serialize.** `sending_messages` and `sending_writes` are separate maps,
so each gate saw half the traffic: a message and a fork were both accepted on one session and the
fork reached the host FIRST. That is the hazard
"an inline verb must not overtake a dispatched one" was written about, outliving the deletion of the
inline path — a map boundary is not a resource boundary. Each gate now consults the other map
through a helper that touches ONE map, because `Mutex` is not reentrant and a combined check called
from inside either gate would deadlock.

**4. REVERSED: "already paused is not a far write".** Shipped hours earlier, and wrong. The gate read
the view, which is a snapshot, so after a successful resume it still read `enabled: false` and `p`
refused a pause the human then could not perform at all. `session_ops::set_enabled` already answers
`Done::AlreadyThere`, a documented SUCCESS, so the far host is authoritative and never stale. One
round trip is the price of a correct answer. The test keeps the half that had value: asserting WHICH
verb crosses.

**5. An immediately refused answer lost the prose.** `submit_answer` closes the overlay before the
write goes out and the remote arm ignored the `Delegation`, so a gate refusal discarded what was
typed under a status line saying nothing was sent. It now reopens on the same stop WITH the text,
which the `NeedText` arm beside it already did for its own dead end.

**6. REVERSED: a create answering 255 returned the form.** Shipped hours earlier with the reasoning
that 255 is usually a host that is simply down, and losing a filled-in form to that is the common
cost. The other side was priced: real create committed, 255 answered, one more Enter made a THIRD
session. A retyped form costs minutes; a stray agent with a worktree costs more, and `create_core`
reserves a fresh id per call so nothing recognises it as a retry. 255 is not proof the write failed,
so it is handled as the post-spawn loss it may be.

**What this says about the method.** Both reversals were decisions I had WRITTEN DOWN with reasons,
and both were wrong in the same way: I priced the cost of refusing and not the cost of proceeding.
Mutation testing did not catch either, because the tests encoded the same assumption as the code.
An adversary running the product did.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

