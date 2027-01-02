---
id: decision-291
title: 2026-12-30 — which failure it was has one definition, not six compromises
date: '2027-01-02T10:59:38Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `remote::fleet::no_document_reason(code)` is the single answer to "a delegated reply
carried no document, why", with `Answer::no_document_reason` delegating to it. Six sites that said
BOTH readings now say the right one: `message_cli.rs` and `app/remote_ops.rs` at the send, create,
audit, steering and remote-message arms.

**Evidence:** #255 fixed this conflation on the Scheduler surface only. The same arm elsewhere read
"needs a pmtui update (Settings → Host updates), or could not be reached" — and `remote_ops.rs`
records exactly why that compromise existed: "ssh exits 255 with empty stdout for a host that is
down, unresolvable or refusing a key, which lands in this arm too — reporting that as 'needs a pmtui
update' sends a human to Settings for a network fault." Saying both was honest while nothing could
tell them apart. `Answer::ssh_itself_failed` made it answerable in #255, and five surfaces kept the
compromise.

**Alternative rejected:** fixing each site's sentence in place. Six formats of one fact is how they
drifted apart in the first place, and this change proved the point ON ITSELF — a first pass left the
method holding its own copy of the clause beside the new free function, because the search string did
not match and the edit silently did nothing. The mutation check found it: the test still passed with
the free function forced, since the create path was reading the duplicate. One definition, then the
mutation killed it.

**Consequence:** the only test on this wording covered the older-build half, at one of the six sites.
That is why the compromise survived #255. `a_create_whose_ssh_never_answered_says_so_rather_than_naming_an_update`
covers the other half and asserts the update advice is ABSENT, which is the part that wasted a human's
time.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

