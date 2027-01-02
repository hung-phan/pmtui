---
id: decision-154
title: 2026-12-10 — a human-only dialog's skip reason names its class, not a marker
date: '2027-01-02T10:56:50Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — in `drive.rs`'s decider-skip reason, a dialog whose class is not
  `DelegableChoice` reads "terminal dialog classification requires human ownership" even when
  `authority_text()` also hits a floor marker. The tier reason still comes first.
- **Why** — the backlog row "an authority marker now outranks the real escalation reason". Since the
  floor reads the rows above the anchor, a word in a heading or path (`prod`) matched on dialogs
  the guard never had to decide, and the audit named that word as the cause.
- **Rejected** — computing the marker only for a `DelegableChoice`, which would behave the same; the
  reorder is the smaller change. Appending the marker to the class reason, which would bring a
  path's `prod` back as a note.
- **Limit** — a dialog that is human-only only because of its chrome, and whose own question names a
  dangerous act, no longer records that the floor hit too. The outcome is the same, and the person
  sees the dialog itself.
- **Evidence** — `a_human_only_dialog_under_a_marker_names_its_class_as_the_reason` fails on a
  revert. No behaviour changes: both branches already set `human_owned_surface`.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

