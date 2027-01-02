---
id: decision-309
title: >-
  2026-12-31 — the occurrence search is bounded by the Gregorian cycle, not by a
  guess
date: '2027-01-02T11:00:02Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `SEARCH_DAYS` is 146,097 — one full Gregorian cycle — and `Cron::scan` skips an excluded
month WHOLE so that span stays affordable. `instant` and the walk saturate.

**Evidence:** the bound had been guessed twice and both guesses were wrong, because each was fitted
to the case that had just failed. Four years cleared nothing; eight years cleared a plain leap day;
`pmtui-codex` then found `0 0 29 feb */7` — leap-day Sundays — whose CONSECUTIVE occurrences
2004-02-29 and 2032-02-29 are 10,227 days apart, and `0 0 */31 jan mon` gapping 4,018 days. Verified
against an independent Python `datetime` oracle over 1900-2150: 212,120 exact-occurrence cases
already agreed, and 80 adjacent-pair cases failed at the horizon.

THE AND RULE IS WHY SUCH GAPS ARE ORDINARY. Before "the cron date pair ANDs when either field is
star-led" (2026-12-31) a restricted day-of-week widened a rule; now it narrows one, so two rare date
fields multiply instead of adding. No bound short of the cycle can be argued for, and the cycle can:
the calendar repeats exactly every 146,097 days, so an expression matching nothing in that span
matches nothing ever.

**The month skip is what makes it affordable, and it was measured.** Stepping day by day would test
146,097 dates per sweep per entry. Skipping to a month boundary when the month is excluded costs
about sixteen thousand for a one-month-in-twelve rule. Release timings for one `next_after`:
`0 9 * * *` **0.1us**, `0 0 29 feb */7` **3.6us**, `0 0 29 * */7` **1.1us**, and the never-matching
`0 0 30 2 *` **215.8us** — the last asked at most once per sweep, because `last_at_or_before`
answering `None` ends `due` before it asks for the next one.

**Rejected: a static "can this ever match?" check at parse time.** It would pay for itself only on a
rule like `0 0 30 2 *`, the DOM-and-month half is the only part provable without walking the
calendar anyway, and 216us once per sweep is already affordable. Ten lines for a case nobody writes.

**Rejected: fitting the bound to these two examples.** Eleven thousand days would pass this review
and fail the next one. The lesson of three attempts is that an arbitrary horizon is the defect, not
its size.

**Consequence:** both finders saturate rather than overflowing. At `i64::MIN`/`i64::MAX` they
panicked in debug, which no operational date reaches but a hand-edited clock does — and a supervisor
that panics on a file anyone can edit is a worse failure than a wrong answer.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

