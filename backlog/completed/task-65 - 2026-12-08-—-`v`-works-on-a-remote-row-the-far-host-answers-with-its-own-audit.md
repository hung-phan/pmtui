---
id: TASK-65
title: >-
  2026-12-08 — `v` works on a remote row: the far host answers with its own
  audit
status: Done
assignee: []
created_date: '2027-01-02T11:02:03Z'
labels:
  - journal
dependencies: []
ordinal: 65000
workflow_history:
  - at: '2027-01-02T11:02:04Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — a second published projection, `view::SessionAudit` (`src/view/audit.rs`), read
off the ledger by one constructor, carrying the newest 100 of each list plus `AuditTotals` — the
real per-list lengths. `pmtui session --audit` is a new READ verb that carries it — the only verb on that surface
that writes nothing and takes no lease. `App::fetch_remote_audit` runs it over the existing
`session_argv`, on the `v` keypress rather than on the 2s poll, and stashes the answer in
`App::remote_audit` keyed on `(host, id)`. `UiMode::Decisions` now carries its host, and a new
`render::AuditSource` is the one resolver both overlay tabs read for their lists AND their header.
`v`'s keybar chip moved from `Applies::LocalAutopilot` to `Applies::Autopilot`, and both audit
titles now name the host through `overlay_title`.

**Why** — the user: *"also when i try to audit, it doesn't work as well"*. The ledger is on the
owning machine, so the key could only refuse.

**What the live render caught, and the unit suite did not** — a scratch tmux server, a scratch
registry and a stub `ssh` wired in through `pmtui.json`'s own `ssh_bin`, so the real binary fetched
a real document over a real keypress. Two defects: a document-wide `truncated` flag made the Turns
tab read `0 (newest only)` when only the decisions were cut (now per-list `AuditTotals`, with each
title saying `2 of 212`), and `audit_header` read THIS machine's view, so a far row's header said
`unknown/(default) · idle` and `disposed 0` above two real far decisions (the header now reads
`AuditSource`, and the decider engine, model and digest cross with the audit). A third was my own
fixture: hand-written JSON whose enum shapes did not match, which the product correctly read as
"this host has no audit verb" — the fixture is now serialized from the published type.

**Evidence** — full suite green (1308 lib + 1482 bin), clippy `-D warnings`, fmt. Two new
remote-gate tests drive the real key handler against a stub ssh; the keyed-stash test is red when
the key is dropped from `AuditSource` ("the local namesake must read its OWN (empty) ledger"). Six
projection tests cover the bound, the newest-end-kept rule, a JSON round trip and reading a
document with a list missing. Three CLI tests cover the document, the bound end to end through
`job::save`, and that two verbs is still a usage error. NOT yet run: the real-tmux suite, the
coverage gate, and a live check against the devbox — the far host needs this build to answer
`--audit`.

**Follow-ups** — the live two-machine check; an independent review before the PR. The projection
deliberately does not carry `advice_inflight`: a parked consult is a fact about THIS machine's pmd,
so a far row shows none. Everything the header needs — the configured decider engine and model,
and the ledger's `digest` — does cross.
<!-- SECTION:FINAL_SUMMARY:END -->
