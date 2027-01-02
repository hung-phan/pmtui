---
id: decision-259
title: 2026-12-23 — the endpoint is read once per decision
date: '2027-01-02T10:58:57Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `row_endpoint` is DELETED. Every caller passes the registry it already holds, through
`launch_endpoint` or `try_launch_endpoint`.

**Evidence.** `pmtui-codex` noted the cancel path resolves an endpoint at `spawn_harvest.rs:378` and
then looks it up twice more, at `:530` and `:1061`, to write receipts. Tracing the rest found the
same shape in `stage` (`spawn_phases.rs:346`). All four callers already had a registry in scope, so
every one of those reloads was a SECOND READ that could disagree with the first — and three of them
were writing a receipt recording where the child ran.

**Why this is not tidying.** Two reads of one fact that can disagree is the defect class behind "a
receipt nobody could read names no server" and "a failed lookup must not erase the endpoint it could
not read", both found in this same branch. `row_endpoint`'s own doc had grown a warning telling
callers to prefer the registry-holding form; a wrapper nobody should use is better deleted than
documented. With it gone the lenient reload is unreachable rather than merely discouraged.

**NOT PROVEN BY TEST.** The behaviour differs only when the second read disagrees with the first —
an unreadable session list between two loads — which is a race a single-threaded test cannot stage.
The whole suite, coverage and the real-tmux suite pass unchanged, which is the available evidence
that nothing regressed, not evidence that the race is closed.

**Rejected.** Keeping `row_endpoint` for a future caller holding no registry. No such caller exists,
and `try_launch_endpoint` is what a new one should use.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

