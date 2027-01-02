---
id: TASK-273
title: 2027-01-01 — a finished far job's transcript, fetched on focus
status: Done
assignee: []
created_date: '2027-01-02T11:05:34Z'
labels:
  - journal
dependencies: []
ordinal: 273000
workflow_history:
  - at: '2027-01-02T11:05:35Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
"when i view the schedule output, i cannot see anything if i am not in the host."

The find that shaped the whole change: it is NOT remote-only. Locally a finished job shows
everything, because the wrapper tees its stream to `job.log`, which outlives the pane. Remotely
there is no `job.log` — the far branch captures the far tmux PANE, and a job's pane dies with the
job. So the panel said "the job is over — its result is on its parent's receipt" and drew nothing:
a file on another machine, named as the parent of a scheduled job that by spec HAS no parent.

`pmtui session --job-log` is a new read verb in `--audit`'s mould, with the inverse gate — job rows
only, where every other verb refuses them. The far side renders, so nothing here parses another
machine's JSON, and its default depth is the local preview's own constant rather than a second
`600`. `RemoteFleet::job_log` fetches in the background keyed `(ssh, id)`, with no TTL on success
because a finished job never writes again, and is asked ONLY from a focused preview whose far pane
is gone — one round trip per finished job somebody looks at.

A tab in the answer becomes a space, not nothing: dropping it drew `red\tgap` as `redgap`, which
misreports the agent's output rather than sanitising it. Found by a wrong expected value in my own
test, which is the only reason I looked.

LIMIT: a job that succeeds RETIRES and deletes its own `job.log`, so a successful far run has no
transcript on any machine. Parity with the host holds for the outcomes the host keeps. The user
asked for a last-run column off the receipt to cover the rest; that is next.

The CLI half was built by a subagent in a worktree and its claims checked here: the gate, the clamp,
the `"command": "session"` discriminator on every exit, and the rendering test re-read rather than
trusted. One reported "limit" was not real — the preview constant it said it could not import was
already re-exported, so the duplicate `600` is now the constant itself.
→ `docs/decisions.md`, "a far job's transcript is fetched when a human looks at it".
<!-- SECTION:FINAL_SUMMARY:END -->
