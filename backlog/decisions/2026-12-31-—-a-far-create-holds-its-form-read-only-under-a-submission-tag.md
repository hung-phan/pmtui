---
id: decision-316
title: 2026-12-31 — a far create holds its form read-only, under a submission tag
date: '2027-01-02T11:00:11Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen.** `n` on a remote host dispatches. The gate is
`WriteKey { ssh, registry, kind: "create", id: CREATE_SLOT }` — ONE create in flight per far
registry — and while it is out the open form is READ-ONLY, carrying the submission's tag. Only `Esc`
acts, and it dismisses. The drain acts on the form only while that tag is still the open one.

**Why a fixed id, not the host label.** The label is presentation and two configured hosts can share
one, which would split a single far registry's gate in two. There is nothing else to key on: the far
side mints the id, so at dispatch time the session has no name.

**Why read-only rather than editable.** A dispatched create cannot be recalled. An editable form
would need the answer matched against every submitted field — tier, engine, worker and decider
model, name, folder, cadence and task mode all ride in the `CreateSpec` — and comparing the goal
alone would miss the rest. Read-only needs no comparison, and it closes the second-`Enter` path that
would make a second session. The lock is checked at all FOUR ways text reaches a form: keys, paste,
the `$EDITOR` write-back, and a pointer. Any one left open defeats the other three.

**Why the tag.** `Esc` dismisses a read-only form while its create is still out, so the human can
open a second one. Both are `UiMode::Creating`, and only the tag tells them apart. Without it, A's
late success closed B, navigated away from it and armed `select_when_listed` for a row B was not
for. A dismissed or superseded answer now REPORTS and does nothing else.

**Evidence.** `pmtui-codex` specified the read-only rule, the fixed key and the tag on review of the
first design, which had the form staying editable and keyed on the label. Four mutations pin the
result: unlocking the keyboard route, dropping the paste guard, ignoring the tag in the drain, and
removing the duplicate gate each fail a named test. The first of those initially passed under
mutation — `far_form` left the cursor off the Directory row, so the keystroke under test landed
nowhere and the assertion compared an unchanged field with itself.

**Consequence.** The gate is one create in flight, NOT idempotency: it says nothing after an unknown
answer, or between two dashboards on one registry. `WriteSlot::pending_detail` exists because this
key's id is a constant, and the quit-time report would otherwise tell a human "create on
devbox.invalid". → "a create that may have happened is not a create that failed".

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

