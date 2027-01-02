---
id: decision-310
title: 2026-12-31 — a clamp is a wrong answer, and a column width is not a cap
date: '2027-01-02T11:00:03Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `cron::instant` computes in `i128` and converts with `try_from`, so an unrepresentable
occurrence is `None`; both finders refuse an instant their zone cannot read exactly. The `NEXT`
column shows a bare `+` past nine days and is padded to exactly [`NEXT_COLS`].

**Evidence:** both found by `pmtui-codex`, who also confirmed the two things this review was asked to
break and could not — 41 paired `pmd --once` starts on one registry produced 41 requests, one per
pair, and holding the state write lock produced none; and a far row with no host zone renders
distinctly from an entry-local one (`? | 0 9 * * *` beside `02:00+1`).

**SATURATING WAS A WORSE FIX THAN THE PANIC IT REPLACED.** "the occurrence search is bounded by the
Gregorian cycle" (2026-12-31) made `instant` saturate to stop a debug overflow. A clamped value is
REPRESENTABLE AND WRONG: `last_at_or_before` then answered an instant 30,592 seconds in the FUTURE,
and `next_after` one 50,400 seconds in the past. Each breaks the contract its own name states, and a
caller has no way to tell. `None` is the only honest answer, and the test now asserts the CONTRACT
over ten extreme instants and five offsets rather than asserting that a clamp happened.

**A FORMAT WIDTH IS A MINIMUM, NOT A CAP.** `{next:<7}` with `FIXED_W` budgeting exactly seven let a
leap-day Sunday draw `00:00+1886` — three cells over — which displaced every later column and clipped
`/far/work` to `/far/wo` at 128 AND 80 columns under real tmux. The day count was also uninformative
at that size: a reader wants "a later day", not 1,886 of them. Nine is the last count that fits.

**Rejected: widening `NEXT`.** The column is budgeted against `FIXED_W`, and widening it to fit an
arbitrary count takes space from TASK and FOLDER on every row to serve the rarest one.

**Accepted, and untested by construction:** the `truncate` inside the column is unreachable, because
`row_next` already bounds what it returns. No test can distinguish it from a bare pad. It stays so a
later change to the marker cannot silently displace every column again, and the source says so.

**Accepted bound:** at 80 columns the `WHEN` column sheds, so a row whose zone is unknown shows `?`
and no rule. That is the same shedding ladder the folder follows, and the form shows the rule whole.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

