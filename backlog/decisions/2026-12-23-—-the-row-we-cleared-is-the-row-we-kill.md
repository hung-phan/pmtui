---
id: decision-255
title: 2026-12-23 — the row we cleared is the row we kill
date: '2027-01-02T10:58:52Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `remove` refuses when the reloaded row's `session_name(id, root)` disagrees with the
terminal name its caller supplied.

**Evidence.** `pmtui-codex` traced it: the caller's name comes from a registry snapshot the CLI read
earlier (`session_cli.rs:623`), while `reach_for_removal` attests the name derived from the row
RELOADED inside `remove` (`session_ops.rs:1075`). The attestation observes the row-derived session
and the kill targets the caller's. If an id is reused with a DIFFERENT ROOT between those reads, the
removal clears one session and kills another — on the SAME server, so no identity check catches it,
and the later lease recheck cannot stand in because it revalidates the NEW launch.

**It was already a written guarantee.** SPEC: "If a new session takes that id and folder first, the
removal MUST change nothing, and it MUST report that the session is no longer the one it was
deciding about." The code's own comment asserted the opposite — "For a row that exists the two
agree: both are `session_name(id, root)`" — and four test fixtures hand-wrote names that disagreed
with their rows, which is how the assumption survived. Those fixtures now ask the registry for the
name, exactly as the CLI does.

**Rejected.** Deriving the kill target from the row instead of the caller. A row that has LEFT the
registry has nothing to derive from, and reaping its pane is the only thing `d` would ever do for
it; that path is why the caller supplies the name at all.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

