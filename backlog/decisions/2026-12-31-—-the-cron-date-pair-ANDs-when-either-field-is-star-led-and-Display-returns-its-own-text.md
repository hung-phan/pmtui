---
id: decision-308
title: >-
  2026-12-31 — the cron date pair ANDs when either field is star-led, and
  Display returns its own text
date: '2027-01-02T11:00:00Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `date_matches` reads `dom_star || dow_star` and ANDs the pair when either holds, ORing
only when both fields are restricted. That is Vixie cron's rule verbatim. `Cron` holds the text it
parsed and `Display` returns it; `PartialEq` is written by hand over the masks, so two spellings of
one rule stay equal.

**Evidence: `pmtui-codex` broke the FIX for "a scheduled occurrence is keyed by its instant"
(2026-12-31), twice over.** The first version compared a whole field to `*`, which made
`0 0 */1 * mon` restrict both date fields and OR a weekly rule into a daily one. Replacing that with
an ABSTAIN rule — a star-led field hands the decision to the other — was wrong in the opposite
direction: `0 0 */2 * *` then fired DAILY, because day-of-week was `*` and matched everything, so the
step was silently discarded. Measured against `cronnext`, which answers the next odd day of the
month. Only the AND is correct, and it is simpler than either attempt.

**Display could not be rebuilt from the masks, and never needed to be.** A mask has lost the step,
so `*/7` in day-of-week collapsed to the single value `0` and printed as `0` — which re-parses as a
RESTRICTED field and selects other days. A list whose first elements sit evenly, `*/31,4`, printed
as `*/3` and gained every third day it never named; the progression check validated the elements
present and not that the progression COVERED the field. Both found by `pmtui-codex`.

EVERY PRODUCTION CALLER FORMATS `ScheduleEntry::cron`, the stored string, and none ever called
`Display`. So the canonical form was a reconstruction with no consumer and two live bugs. Holding
the text makes the round trip exact by construction, and the expansion it used to assert is now
asserted by comparing two spellings for EQUALITY, which is the property that actually mattered.

**Rejected: storing the step per field to make the reconstruction right.** It is more state than the
text it would rebuild, and it would still be a second encoding of the same rule.

**Accepted bound, not fixed: a legacy day index has no zone.** Changing an entry's zone between the
last old-build sweep and the first new one can spend a different day and duplicate ONE firing.
`pmtui-codex` verified 691,204 unchanged-zone combinations pass and reproduced the duplicate across
a UTC-10 to UTC+14 move. A day index simply does not record the zone it was written in, and the
conservative bound is the over-stamp that lost two midnights — so the condition is documented on
`SchedulerState::fired_day` and in `docs/SPEC.md` instead.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

