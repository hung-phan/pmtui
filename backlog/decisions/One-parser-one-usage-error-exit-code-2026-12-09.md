---
id: decision-48
title: One parser, one usage-error exit code (2026-12-09)
date: '2027-01-02T10:54:53Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Daemon and job engine" group in `docs/decisions.md`.

- **Decision** — pmd's main parser returns `CliAction::UsageError` for a missing or unparseable
  flag value, so it exits 2 like an unknown argument instead of 1 through `Result`. The help
  sentence now covers the whole binary rather than Doctor alone.
- **Evidence** — one parser answered 1 and 2 for two kinds of usage error, while
  `parse_doctor_args` beside it already returned `UsageError` for a missing value. The HELP line
  claiming "usage errors exit 2" sat in a Doctor-scoped sentence, so the EXTERNAL contract was
  ambiguous and the internal inconsistency is what justified the change — not the help text, which
  was widened to match rather than cited as the reason.
- **Consequence** — review reported the same inconsistency in pmtui's own parser. MEASURED FALSE:
  `pmtui --registry`, `pmtui --socket`, `pmtui --bogus` and `pmtui spawn --nope` all exit 2 and all
  print the usage document, because `parse_dashboard_args`' `anyhow` error is wrapped into a
  `spawn_cli::UsageError` before it reaches `main`. Only pmd had the split.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

