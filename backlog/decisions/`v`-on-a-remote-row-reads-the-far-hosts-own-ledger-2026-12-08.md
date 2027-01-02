---
id: decision-74
title: '`v` on a remote row reads the far host''s own ledger (2026-12-08)'
date: '2027-01-02T10:55:21Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `pmtui session --audit` is a new READ verb that answers `view::SessionAudit`: the
  session's `decider_runs`, `autopilot_events`, `advice_queue` and `turn_trace`, bounded to the
  newest `AUDIT_MAX` (100) of each, plus `AuditTotals` (how many there really were, PER LIST), the
  configured decider engine/model and the ledger's `digest`. `v` on a remote row fetches it with one
  ssh ON THE KEYPRESS, stashes it in `App::remote_audit` keyed on `(host, id)`, and both overlay
  tabs read it through the ONE resolver `render::AuditSource`.
- **Why** — the lists live in the owning host's ledger, which this machine cannot read, so `v`
  could only refuse. The user asked for it directly: *"also when i try to audit, it doesn't work as
  well"*.
- **Not on the poll.** The poll runs every 2s per host; the audit is wanted only while a human is
  reading it, and `DeciderRun` carries the question, the policy and the reason, so a document per
  host per poll would be the largest thing on the wire for nothing. The ssh connection is already
  held open (`host::multiplex`), so one round trip on the keypress is ~100ms.
- **Keyed, not merely stashed.** Two machines can hold the same id and `row_order` sorts local
  first. An unkeyed stash would draw one machine's decisions under the other's title — the
  `(host, id)` family of bugs, this time in what a human READS rather than in a write.
  `a_stashed_remote_audit_is_drawn_only_for_the_row_it_came_from` fails on exactly that when the
  key is dropped.
- **And it removed two of the surviving id-only lookups.** `render/decisions.rs` and
  `render/turns.rs` both did `find(|v| v.id == id)`, safe only because the overlay could not open
  on a far row. `AuditSource` resolves `(host, id)` for the lists AND for the header, so that
  safety is no longer load-bearing.
- **`turn_trace` is in the projection** though the user named only the three decision lists: the
  overlay has two TABS, and a projection feeding one would leave the other silently empty, which
  is the half-fix shape two reviews have already caught in this work.
- **A count cap, not a byte cap** — deliberately, and unlike `spawn::fit_receipt`: nothing refuses
  an over-long audit, so the worst case is a slow frame rather than a document its reader rejects.
  Each tab's title reports ITS OWN cut: the Turns tab as `N of M`, the Decisions tab as a note
  (see the entry above — that tab merges two lists, so a ratio there compared two populations).
- **TWO DEFECTS CAME OUT OF THE LIVE RENDER, not out of a test.** A single document-wide
  `truncated` flag made the Turns tab say `0 (newest only)` while only the decisions were over the
  bound, so the bound is now per-list totals and `truncated()` is derived from them. And
  `audit_header` read THIS machine's `ProjectView`, which for a far row has no decider config and
  an empty digest: the header printed `unknown/(default) · idle` and `disposed 0` directly above
  two real far decisions. The header now reads `AuditSource`, and the engine, model and counters
  cross with the audit. Both were invisible to the unit suite and obvious on screen.
- **Skew** — the wrapper has no `deny_unknown_fields` and every list is `#[serde(default)]`, so a
  fleet mid-upgrade still shows an audit. A host without the verb is told apart by the CONTRACT (a
  document with no `audit` field), never by error wording, because an older pmtui's
  `unknown argument` and a new build's usage error both exit 2.
- **Evidence** — `the_decision_log_comes_from_the_far_host` and
  `an_older_remote_without_the_audit_verb_says_so` drive the real key handler against a stub ssh
  whose document is SERIALIZED FROM THE PUBLISHED TYPE; the first cut of that fixture was
  hand-written JSON whose enums did not match, the whole document failed to parse, and the test
  read that as "the far host has no audit verb". Plus six projection tests and three CLI tests.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

