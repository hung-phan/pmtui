---
id: decision-3
title: A status line names a session by its label, and the id stays in the CLI
date: '2027-01-02T10:54:07Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — every dashboard status line names a session by `App::shown_name(host, id)`, the
  label the list, titles and overlays draw. Wording built where only the id is known
  (`session_ops`, which the CLI's JSON `detail` shares; a far host's `detail`; `send.rs`'s receipt)
  is renamed at the dashboard's boundary by `naming::lead_with_name`, which swaps a LEADING whole-
  word id. A line about a row gone from the list keeps the id. The CLI and JSON are unchanged.
- **Evidence** — the 100x28 gallery: selecting the row drawn as `Release Gate` printed
  `selected needs-review`, an id the screen never showed. About 110 sites across 15 files did the
  same. The human chose this scope over fixing only the switcher.
- **Rejected** — threading a display name through `session_ops`: its wording is the JSON
  `detail` agents read, and an agent addresses a session by id. Substituting at render time: the
  status is plain text by then, and a blind replace would rename an id inside an unrelated word.
- **Consequence** — a test of a status line MUST use a row whose label differs from its id and
  assert the id is ABSENT. Every existing fixture had label == id, which is why no test failed
  when the sites were converted and why none would catch a site reverting.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

