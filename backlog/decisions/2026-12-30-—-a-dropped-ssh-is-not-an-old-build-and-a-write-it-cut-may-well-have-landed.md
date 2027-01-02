---
id: decision-286
title: >-
  2026-12-30 — a dropped ssh is not an old build, and a write it cut may well
  have landed
date: '2027-01-02T10:59:32Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `Answer::ssh_itself_failed` names the 255-or-signal reading once, and the Scheduler tab's
delegated write uses it to split the unparseable-answer arm. A dropped link now says "the connection
failed, so the change may or may not have landed — read the list again before trying once more". An
answer that really is unparseable keeps the update advice.

**Evidence:** measured by the far pmtui host on a real fleet, with a wrapper `ssh` that cut only
schedule writes. Every cut reported "devbox needs a pmtui update (Settings → Host updates), or could
not be reached". ssh reports its own failure as 255 with empty stdout, which `parse_schedule_result`
reads as no document — the same arm a pmtui too old to know `schedule` lands in. So a network fault
sent a human to Settings.

The second half is worse: the writes had LANDED. Over 8 creates with a real `kill -9` of the ssh
client and its master, 0.03–0.16 s in, the entry was already on the far host in 7 of the 8 checked
before retrying, and every retry still produced exactly one entry. `run_delegated_read`'s own doc
already names the hazard — "a timeout does not undo the far write, and 'could not reach' for a write
that happened invites a duplicate" — and this surface was doing precisely that in its status line.

**Alternative rejected:** telling the reader the retry is safe. It is, on every verb here — `--op-id`
for create, `--expect` for edit and delete, and enable/disable being absolute — but a retried EDIT
whose first attempt landed is refused with "has changed since you read it", which blames another
writer for the caller's own write. Promising safety would set that up. The text sends the reader to
the list instead, and the edit case is its own backlog row.

**Consequence:** the test that should have caught this,
`an_older_far_pmtui_and_an_unreachable_one_are_both_reported_and_neither_is_a_success`, asserted only
the older-build half while its doc comment claimed both. It now asserts both, and that the ssh case
never mentions an update. A fourth reader of an exit code on this path uses `ssh_itself_failed`
rather than writing `Some(255) | None` again.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

