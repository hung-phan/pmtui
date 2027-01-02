---
id: decision-142
title: Version skew is told by a contract field, never by error wording (2026-12-04)
date: '2027-01-02T10:56:36Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Registry and leases" group in `docs/decisions.md`.

- **Decision** — every `pmtui session` result document carries `"command": "session"`, on EVERY
  exit including a usage error (`src/bin/pmtui/session_cli.rs`). A caller that does not find it
  concludes the host's pmtui predates the surface. The dashboard's reader is
  `app::remote_ops::parse_remote_result`.
- **Evidence** — measured against the installed 0.2.6: `pmtui session --pause --id foo` reaches
  the DASHBOARD argument parser and answers `unknown argument "session"` with exit **2**. A new
  build's own usage error is also exit 2, so the code alone cannot separate "this host needs an
  update" from "I typed it wrong". There is also no `--version` to probe: `pmtui --version` is
  itself an unknown argument. Confirmed live end to end — pressing `p` on a remote row backed by
  the real dev-dsk renders "devbox needs a pmtui update (Settings → Host updates)".
- **Rejected** — matching the error text. That is the mistake `install.sh --check` already paid
  for, where telling an old installer apart by its phrasing told every pre-feature machine its
  network was down. Also rejected: adding `--version`, which does not help against a host that
  predates it.
- **Consequence** — the field is load-bearing and may not be renamed or made conditional. A new
  verb must keep printing it on its usage path, which is why the usage document is returned as an
  Action and printed verbatim rather than through `spawn_cli::UsageError` (that wrapper prefixes
  `pmtui: ` and appends a `see --help` line, which made the `--json` document unparseable).
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

