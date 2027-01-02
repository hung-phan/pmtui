---
id: decision-72
title: A receipt is bounded by its reader (2026-12-08)
date: '2027-01-02T10:55:19Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `write_receipt` sheds `ReceiptWork::touched` until the SERIALIZED document fits
  `MAX_REQUEST_BYTES`, and records the real count in a new `touched_total`, absent when nothing was
  cut. `TOUCHED_MAX` (256) caps the count first, so the ordinary path serializes once.
- **BYTES, NOT ENTRIES, and the first cut got that wrong.** It capped the count at 256 and claimed
  the rest of the document could not reach the limit behind it. A review MEASURED that false: 256
  paths of 174 characters plus a maximal `JobResult` serializes to 67,801 bytes against the 65,536
  cap. `touched` is raw `git diff --name-only` output with no per-entry clamp, and `SUMMARY_MAX` +
  `DETAIL_MAX` (plus the summary copied into `error.message`) already spend ~25 KB, so a monorepo
  with long repo-relative paths still reached the infinite re-dispatch below. Shedding is now a
  halving search against `to_vec_pretty` + a newline — the encoding `write_json_atomic` uses,
  because a cap checked against a different encoding is not a cap.
- **Why** — `read_receipt` refuses anything over `MAX_REQUEST_BYTES`, and `touched` was the
  receipt's ONE unbounded field: every other worker-authored string goes through
  `JobResult::clamped`. A job that commits enough files wrote a receipt its own reader rejects —
  and an unreadable receipt reads as NO receipt, so `settle_without_row` finds `previous = None`,
  `claim && previous.is_none()` holds, and the broker dispatches the same Message as a NEW child.
  The next run writes another oversized receipt, so it never settles. That is the tombstone
  guarantee `spawn/files.rs` states in its own doc — "a cleaned-up request can never be answered
  with a second child" — broken by its own size cap.
- **Evidence** — `a_receipt_with_too_many_touched_paths_is_cut_to_fit_and_says_so`, which now has
  a second leg carrying 256 long paths beside a maximal `JobResult`. With the byte check reverted
  to the count-only cap it fails on "a BYTE-bounded receipt is readable however long its paths
  are"; with the bound removed entirely, on "a receipt this writer produced must be readable".
  Both ARE the defect.
- **Shape** — "keep the answer, name what went", as `JobResult::clamped` and `checkpoint.json`
  already do: a parent must still be able to tell a 3-file job from a 4000-file one.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

