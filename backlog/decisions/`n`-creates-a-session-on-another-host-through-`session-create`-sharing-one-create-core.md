---
id: decision-2
title: >-
  `n` creates a session on another host through `session --create`, sharing one
  create core
date: '2027-01-02T10:53:51Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — the create form has a Host row (shown only when `pmtui.json` names a host,
  defaulting to the selected row's machine and that row's far folder). A remote host delegates
  `pmtui session --create '<CreateSpec JSON>'`; that host's pmtui runs `create_core::create`, the
  same core `n` now uses locally, then starts a Standard row with `launch::start_undriven`. The
  document's `id` is the new row's. The far directory must already exist; a refusal keeps the form
  open with every field intact.
- **Evidence** — a human pressing `n` on a devbox row got a LOCAL session. Only the owning host may
  write its registry, so the only correct route is that host's own pmtui, as for every other
  delegated verb. A real-binary run against a stub-ssh second fleet created the far row with its
  tier and goal while this machine's registry stayed empty.
- **Rejected** — flags per field (`--goal`, `--message`, `--tier` are already verbs, so the parser
  would need a create mode); a far `mkdir` (no one there to confirm it, and the local dashboard's
  offer would make the folder on the wrong disk); the far side starting a pmd for an Autopilot row
  (a CLI on somebody else's machine may probe for one, never start one — the `--restart` rule);
  a spawn request (that needs a dashboard running on the far host).
- **Consequence** — `CreateSpec` is a wire format: `deny_unknown_fields`, so an older far host
  refuses a field it cannot honour. A far pmtui that cannot read the request answers a
  `"command":"session"` document with `state: "usage_error"` (no `--create` yet, or a spec field it
  lacks); this build only sends a spec it wrote itself, so the dashboard reads THAT STATE as
  version skew and says "needs a pmtui update" — by the contract, never by the wording. A far pmtui
  that predates `session` entirely is told apart the usual way (no such document). Model choices
  still come from THIS machine's CLI catalog.
- **Consequence, from review** — a create seeds its state dir BEFORE the registry push, so a
  contended lease (exit 3, "nothing was written") or an id another pmtui took meanwhile used to
  leave an orphan dir; both now purge it, and the id is re-checked under the lease. A
  not-started far agent points at `r`, never Enter, which attaches on an enabled far row.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

