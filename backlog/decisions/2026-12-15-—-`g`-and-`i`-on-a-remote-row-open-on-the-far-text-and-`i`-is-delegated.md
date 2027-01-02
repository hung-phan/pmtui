---
id: decision-161
title: >-
  2026-12-15 — `g` and `i` on a remote row open on the far text, and `i` is
  delegated
date: '2027-01-02T10:56:58Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `pmtui session` gains a READ verb, `--steering`, answering the session's goal and
  directive, and two writes, `--directive <text>` and `--rescind-directive`, through the same
  `edit::apply_directive_edit` / `edit::rescind_directive` the local `i` uses. On a remote row `g`
  (and `m`'s goal prompt) and `i` read `--steering` on the keypress and seed the field with it;
  `i` saves through `--directive`, `^X^R` through `--rescind-directive`, and `^X^E` returns the
  editor's text to the field, as a far goal's does. `i`'s chip moves from `LocalAutopilot` to
  `Autopilot`.
- **Why** — asked for directly: the remote goal field always opened empty, so editing a far
  session's direction meant retyping it blind, and `i` refused a remote row outright.
- **Inline, not on the poll** — the read is one short round trip over the held-open connection,
  the same call `v` makes for the audit; putting two files per row on the 2s poll pays for text
  nobody is looking at.
- **A failed read opens the field EMPTY, with the status saying why**, rather than refusing: an
  older far pmtui answers exit 2, and refusing would take away the goal edit it already supported.
  An empty save keeps the far text, so the hazard stays "replace what you cannot see", never
  "blank it". The band no longer claims either way; the status does.
- **Rejected** — a flag on `EditingGoal` for "the far text was read": 42 test constructions for a
  band that the status line already covers.
- **Trust** — the far text is another machine's and is drawn on this terminal, so
  `parse_remote_steering` bounds it at 256 KiB and drops every control byte but a newline. The
  directive keeps its meaning across the wire: it can only restrict the decider. `--directive` is
  a CLI any process on that host can run, as `--goal` is; that adds no capability, since such a
  process can already write `directive.md`. A review found that the first filter also dropped
  TABS, so an unedited Enter rewrote a tab-indented far goal without them; tabs are kept now, and
  an unedited save sends no `--goal` at all. Bidi and zero-width characters are dropped with
  `state::is_invisible_or_directional`, the checkpoint's rule (a ZWJ emoji sequence therefore
  splits).
- **Evidence** — CLI tests for all three verbs (read, idempotent write, idempotent rescind, empty
  refused, missing row refused); remote-gate tests that `g` and `i` seed from the far answer, that
  `i` saves, rescinds, keeps on an empty save and delegates an `$EDITOR` save, and that the parser
  strips control bytes. A real pmtui against a stub `ssh` over a scratch far registry opened `g` on
  the far `brief.md`, saved an `i` edit into the far `directive.md`, and `^X^R` removed it.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

