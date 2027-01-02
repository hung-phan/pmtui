---
id: decision-26
title: A confirmation is LOCAL, so it may not read the local registry either
date: '2027-01-02T10:54:30Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `ConfirmTarget` (`app/remote_ops.rs`) resolves the selected row for a confirmation
  on either machine: from the registry for a local row, from the fleet's own listing for a remote
  one. `begin_delete` and `begin_restart` both use it.
- **Evidence** — written as a test first, and it failed: `d` on a remote row answered "alpha is
  gone from the list" and never opened its confirmation, so a remote session could not be closed
  from the dashboard at all — even though `remove_project` had delegated `--remove --yes` correctly
  since v0.3.0. This is the FOURTH bug of the shape the remote invariants name: a prompt that is
  built from state only this machine has. The far tmux name is computed from the listing's root
  (`session_name` is pure) and is unused on the delegated path, so a host that has not answered yet
  still confirms.
- **Rejected** — giving the confirm state an `Option<host>` instead: the handler below it already
  routes by `ProjectView::host`, and a second copy of "which machine" is how the two drift.
- **Consequence** — any new confirmation goes through `confirm_target`. A remote-gates test exists
  for both keys.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

