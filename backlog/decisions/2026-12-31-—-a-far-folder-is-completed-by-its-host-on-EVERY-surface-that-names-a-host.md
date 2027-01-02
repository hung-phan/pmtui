---
id: decision-301
title: >-
  2026-12-31 — a far folder is completed by its host on EVERY surface that names
  a host
date: '2027-01-02T10:59:51Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `App::tend_far_dir_completion` resolves the form to tend through one
`far_completing_form` accessor covering both surfaces that hold a `CreateForm` with a Host row: the
create overlay in `UiMode::Creating` and the Scheduler form, which lives beside `UiMode::Schedule`
rather than inside it.

**Evidence:** reported from use — the Scheduler's Folder row offered no completion at all when the
task was aimed at a remote box, and completed normally for a local one. The cause is a pairing, not
a missing feature: `CreateForm::refresh_dir_completion` SUPPRESSES local completion the moment
`host` is `Some`, on the correct reasoning that this machine's disk cannot answer for another one,
and hands the answer to the far ask. The far ask then only ran for `UiMode::Creating`, so the
Scheduler form got neither half. A new test fails on the old code at the ghost assertion
(`the_schedule_form_on_a_far_host_offers_that_hosts_directories`) and passes on the new.

**Rejected:** tagging the outstanding ask with the surface that asked. `apply_far_completion`
already requires the host AND the text to match, and the two modes are exclusive, so a completion
that survives a surface switch is one computed for the identical host and identical text — the
right answer for whichever form now shows it.

**Consequence:** a THIRD surface that puts a host on a `CreateForm` must be added to
`far_completing_form`, or it silently offers no completion rather than a slower one.
`UiMode::ConfirmCreateDir` holds a form and is deliberately absent: it is a yes/no prompt with no
folder row to type in. → `docs/SPEC.md`, the Scheduler form's Folder rule.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

