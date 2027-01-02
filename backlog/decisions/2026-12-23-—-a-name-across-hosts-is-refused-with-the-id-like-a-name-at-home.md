---
id: decision-233
title: 2026-12-23 — a name across hosts is refused with the id, like a name at home
date: '2027-01-02T10:58:24Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `send_across_hosts` keeps the whole `HostAnswer` instead of only `.registry`, and when
no far session's id matches the address but one or more are NAMED it, refuses with the id to use —
qualified as `<id>@<label>` — through the same `name_hint` the local arm now calls. The refusal sits
ABOVE the hop ledger and the reply invitation.

**Evidence, measured from a SECOND MACHINE.** The pmtui on the laptop ran both probes against
`36b7112` and reported the documents: `--to pmtui-claude@<host>` gave exit 1 and
`"detail":"pmtui-claude is gone from the list"`, while `--to agent-manager@<host>` gave exit 0 and
delivered. Its listing shows this session as id `agent-manager`, name `pmtui-claude`, live. So a
sender was told a LIVE peer was dead, on a name that host itself publishes. The local arm has
answered a name with its id since it was written (`message_cli.rs`), so the two surfaces had drifted.

**AND THE SAME PROBE FOUND THE HOP SPEND, though NOT in the form I first wrote.** The refused
by-name send reported `hop 1` and the delivered send right after it `hop 2`, and I read that as one
budget being spent. `pmtui-codex` corrected it: `hop_path` keys the ledger by the WHOLE address, so
`pmtui-claude@host` and `agent-manager@host` are SEPARATE files and those two numbers cannot be
compared. What the probe does establish is that a refused address wrote a hop ledger of its own at
all — a budget spent on a send that never happened.

**AND THE HINT CAN STILL POINT AT THE WRONG PEER.** `pmtui-codex`: a hidden JOB whose id equals a
visible peer's display name is not in the listing, so "no session with that id" is read from a
document that cannot establish it, and the hint then names a different, real peer. Accepted, because
the answer is strictly better than "is gone from the list" and the alternative needs the far host to
report its job rows — a wire change. The limit is recorded so nobody reads the hint as proof. The local arm states the rule it broke: a job is "refused HERE — before the hop ledger, so
it costs no budget". Putting this refusal above the ledger closes both findings at once, and the
ledger still advances for a send that was actually ATTEMPTED, which is the runaway it bounds.

**No second round trip.** `fetch_document` already returns the far listing one line above, and
`SessionSummary` carries the normalized `name` beside the `id` (`src/view/summary.rs:27,31`); the
sessions were simply discarded. An older far host that omits `name` degrades to today's behaviour.

**GATED ON A NAME MATCHING, not on the id being absent.** Refusing every absent id would also change
the answer for a genuinely missing session and for a far CHILD JOB, which the listing omits by
design — two behaviour changes nobody measured.

Pinned by `a_cross_host_name_is_refused_with_the_id_and_spends_no_hop`, which asserts the id appears
host-qualified, that "gone from the list" does not, that no invitation was recorded, and that no hop
was spent.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

