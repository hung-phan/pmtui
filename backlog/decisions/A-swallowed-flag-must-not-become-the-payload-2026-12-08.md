---
id: decision-70
title: A swallowed flag must not become the payload (2026-12-08)
date: '2027-01-02T10:55:16Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `message_cli::parse` and `spawn_cli::parse` gain the `KNOWN_FLAGS` missing-value
  guard `session_cli` already had: a value that is one of the surface's own flags is a MISSING
  value, tested against the LIST and never against a leading dash.
- **Why** — `pmtui message --to bot --message --json` stored the literal `"--json"` as the message
  and typed it into another agent's pane as its next turn; `pmtui spawn --message --json` dispatched
  it as a child job's whole first turn. `session_cli` learned this from a real incident and its two
  siblings never did — the "one surface knows a rule its sibling does not" pattern the review named
  with five instances.
- **NOT a dash test**, for the reason already recorded on the session surface: `--message` carries
  human prose, and refusing anything beginning with `-` rejects a legitimate message.
- **Evidence** — `a_flag_where_a_value_belongs_is_a_missing_value` on both surfaces, each asserting
  the refusal NAMES the swallowed flag, plus a prose-starting-with-a-dash case that must still pass.
- **And a drift guard, added after review** — `every_value_flag_is_known` holds
  `VALUE_FLAGS ⊆ KNOWN_FLAGS` on both surfaces. The two tables are hand-maintained, and a value
  flag missing from `KNOWN_FLAGS` is precisely the defect above restored silently: the guard cannot
  see it, so it is accepted as the value of the flag before it. Checked by deleting `--ack` from
  the table, which the guard then names. The BOOLEAN half has no such check and cannot easily have
  one — those flags are the `match` arms themselves and nothing enumerates them twice — so it
  keeps the "add a new argument in the same commit that parses it" note the session surface
  already carried.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

