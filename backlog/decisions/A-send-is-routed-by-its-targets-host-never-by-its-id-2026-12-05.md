---
id: decision-99
title: A send is routed by its target's host, never by its id (2026-12-05)
date: '2027-01-02T10:55:48Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `send::SendTarget` carries `host: Option<String>`, resolved once when the field
  opens, and `plan_send`/`deliver_remote` read it. `App::remote_host_of` is gone. The stop check
  in `plan_send` and the answer overlay in `prompts.rs` key on `(host, id)` from ONE view.
- **Evidence** — an id is not unique across a fleet: the same project checked out on two machines
  gives two rows the same id, which `tests/remote_gates.rs` already knew for the SELECTION ("two
  machines can hold the same session id"). `remote_host_of(&t.id)` matched on id alone, and
  `plan_send` returned `SendPlan::Send` the moment it answered `Some` — so pressing `s` on the
  LOCAL row skipped `send_decision`, the pane probe, the attached-human gate, the unsent-draft
  gate and the chat lock, and the delivery then picked whichever row the list held first. Found by
  an independent reviewer agent reading this diff; the local gates are exactly what AGENTS.md's
  "Pane input" section exists to protect.
- **Rejected** — keying the lookup on `(host, id)` but leaving it a lookup: the target already
  resolves everything else ONCE at open precisely so a selection change cannot re-target the send,
  and a lookup at delivery reintroduces that. Also rejected: treating a host-bearing target with
  no matching row as local — the far host is the authority on whether that session exists, and
  falling back to a local pane of the same name is the defect.
- **Consequence** — a target naming a host is delegated even when no row matches its id; the far
  host answers "no such session". Any new field on `SendTarget` must be decided at open, not
  derived at delivery.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

