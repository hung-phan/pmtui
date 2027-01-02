---
id: decision-175
title: >-
  2026-12-18 — an overlay's key labels do NOT outrank its status (tried,
  reverted)
date: '2027-01-02T10:57:15Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Finding** — at 80x24 the composer's four chips go key-only (`Enter · ^X^E · ^X^D · Esc`) when a
  status needs its reservation, even one as idle as "selected hands-on". The cost the clear chip's
  entry records ("a fourth chip costs the composer its labels at 80 columns").
- **Tried** — keep the labels whenever they fit with `KEYBAR_STATUS_FLOOR` columns left, truncating
  a status that `status_is_failure` does not match.
- **Why it was reverted** — the independent review: in an overlay the status is very often a
  REFUSAL of the thing just tried, raised with the overlay still open — `SendPlan::Refuse`'s
  "attached there — type it in that pane", "too long (N KiB) — …", `pane_refusal`, create-form
  refusals, "press Enter to try again" — and none says "failed" or "could not". Those were cut to
  about 13 columns where they had up to 39. A refusal that cannot be read is worse than a chip
  without its word. The Confirm overlay's "any other key cancels" note was also lost on that path.
- **What a real fix needs** — to tell a status raised IN this overlay from one left over from
  before it opened (a stamp on the status, set where it is written), not a predicate over its
  wording. Not done: every write site would carry it.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

