---
id: decision-263
title: 2026-12-23 — a proved absence is not killed again
date: '2027-01-02T10:59:02Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** When `attest` answers `ThisLaunchIsGone`, the removal issues NO kill. `Reach` gains
`AlreadyEnded` for that, and the row is still removed.

**Evidence.** `pmtui-codex` raised it as a residual: `ThisLaunchIsGone` and `StillRunning` shared an
arm, so a removal killed even when the launch's own server had just said the pane was gone. A kill
then could only reach a session that took this name on that same incarnation between the attestation
and the kill — because the binding proves the SERVER INCARNATION, not the session instance, which
`classify_bound_kill`'s own doc states.

**Why the speculative kill was not a safety net.** The absence it was hedging against had already
been proved, on the server that owns the launch, by the identity-aware listing — strictly better
evidence than a kill's own diagnostic, and obtained one command earlier. So the hedge added no
information and was the only way this path could destroy something.

**Rejected.** Carrying a session-instance stamp (`session_created`) into the bound condition
alongside the server's. That is the larger fix the row named, and it needs a stamp the row does not
record; not issuing a kill nobody needs is smaller AND removes the window entirely rather than
narrowing it. Recording the row instead of fixing it was also rejected, on the human's challenge:
the small fix was available and the row named only the large one.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

