---
id: decision-348
title: the Scheduler form names the engine and the model
date: '2027-01-02T11:00:54Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01. The other half of the human's ask. `--agent` and `--model` shipped on the command line
the same day and the four documents all said the view had no field for either; now it has two, under
Task, stepped with `←→` like the Host row.

`(default)` IS A VALUE. `app/spawning.rs` resolves a request with no engine to
`args.agent.unwrap_or(parent_engine)`, so writing an engine where the form read `(default)` would pin
a task that was meant to follow that fallback. The Agent row therefore steps
`[(default), claude, codex]` into a field of the form's own, and `form.engine` — the create form's
Engine toggle — is left alone.

A MODEL NEEDS AN ENGINE TO BELONG TO. On `(default)` the catalog is empty, so the Model row cannot
move and the hint says which row to set first, rather than naming a key that does nothing. Flipping
the Agent drops a model picked for the old engine, which is the create form's own rule for its
Engine toggle.

A FAR EDIT CANNOT CLEAR EITHER ONE, and is refused rather than sent. `schedule --edit` applies a flag
it was given and changes nothing for a flag it was not — the CLI's own comment says there is no
spelling left for "go back to the default" — so a dashboard that sent nothing would report a save it
never made. The refusal names the limit and the way out: remove the task and make it again. A local
edit clears both, because it writes the file itself.

Verified on a real dashboard over a private socket, not only in tests: the form drew
`Agent < claude >` and `Model < claude-opus-4-6[1m] >` from the live catalog, and the saved
`schedules.json` carried both keys. Ten unit tests cover the rows; three of them die when the create
arm writes `None` again, and one dies when the far create drops the flag.
→ "a scheduled task names its engine, through the flags a spawned job already had" (2027-01-01), for
the field and the flags this builds on.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

