---
id: decision-216
title: 2026-12-22 — a socket path is an address, not a server process
date: '2027-01-02T10:58:03Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** A row records the server PROCESS its launch ran on — `<pid>:<start_time>`, both reported
by tmux — and an absence is this launch's absence only when the server reporting it is that one.
`Driver::observe_server` returns ONE observation, who answered and whether the exact target is there,
from a single tmux connection. The comparison lives in broker policy as `Attested`, whose three
negative variants share one cleanup decision and nothing else.

**Evidence.** `pmtui-codex` moved a live private socket away and started a NEW tmux server at its
former path. The replacement listed its sessions successfully and correctly omitted the child, so the
broker read `Gone`, published `Done`, removed the row and deleted the worktree — while `list-clients`
on the ORIGINAL still showed a viewer attached to the original pane. Verified at the same time:
original pane alive, checkout absent, row absent. No malformed signal, no classifier error, no failed
command, no second result. Both servers answered honestly about themselves; nothing short of an
identity tells them apart. It reproduced the same state against `9fb87d1` built from a git archive,
which is how we know the defect is older than the `Liveness` work rather than a regression of it.

**Why `<pid>:<start_time>` and not `/proc`.** Measured on real 3.6a servers: `#{start_time}` is the
SERVER'S, not a session's — two sessions created two seconds apart report the same value — and
`display-message -p` answers on a live but EMPTY server, which is where `list-sessions` exits 0 with
zero lines and a per-row format therefore carries nothing. `pmtui-codex` warned about exactly that
trap, and its own sketch was pid plus `/proc` start-time plus boot id, which is Linux-only and needs a
second source that can race the listing. tmux reports both facts in one response, so there is no
second observation. It also read tmux 3.0's source — `tmux.1:4227`, `format.c:907`, `server.c:193` —
and found server start time documented and populated that far back, which spares every 3.0 host the
conservative path. That part is a source read, not a runtime measurement.

**What it proves, and the three things it does not.** Two LIVE servers in one PID namespace cannot
share a pid, so a different answering pid proves the answerer is NOT the expected server. It does not
prove the expected server died. It is not a launch identity. And it does not prove a session of the
same name was never recreated on the same server. `pmtui-codex` named all three after watching me
slide towards the first.

**Alternative rejected.** Comparing by socket path, which is what every reader did before: an address
is answered by whatever process holds it. Also rejected: querying the identity after the launch. It
has to come from the `new-session` that made the session (`-P -F`), because a later query is a second
observation and can answer about a different server than the one that hosted the launch.

**ONE CLASSIFICATION DECIDES THE WHOLE OUTCOME, not just the cleanup.** The first version of this
asked twice — a liveness probe decided whether the wrapper's exit was required, and the identity
decided only whether to prune — and `pmtui-codex` showed what that costs: with the child held BEFORE
it emitted anything, a replacement server's absence skipped the completion requirement and published
`ended_without_result`, which a job is given ONCE, while the original pane and its viewer were alive.
A stable mismatch needs no race between two calls; it only needs two questions. So only
`ThisLaunchIsGone` may finalize alone, and every other verdict may publish only on the wrapper's
independent completion. The rowless orphan sweep has the same rule and no row to fall back on, so
`ReceiptSession` carries the identity too — an empty one is unverifiable and never finalizes.

**IDENTITY FIRST, PRESENCE SECOND.** A tmux session name comes from the row's id and root alone, so
every server can hold one. A session of that name on a server that is not this launch's is a NAMESAKE:
it must not stand in for this launch, and it must not block a genuinely wrapper-proven outcome either.
The cancel path reads the same observation — a raw `Running` from a stable replacement authorized a
TERM and then a KILL against a namesake, and a raw `Gone` from it licensed the prune on a mismatch
already known.

**THE ANSWER BEFORE THE MARKER, where the marker is the only record.** A cancel's intent lives in a
marker file, so publishing `cancelled` writes the receipt FIRST and clears the marker only once the
answer is durable. The mismatch arm got its own copy of that tail and promptly lost the ordering —
`pmtui-codex` injected a failing receipt write with the marker still removable and watched one sweep
erase the intent, after which the durable answer became `ended_without_result`. The duplicate is gone.
The result-wins arm clears first ON PURPOSE: the job's own result is durable evidence that outlives
the failure, and the ordinary harvest republishes it, which `pmtui-codex` confirmed by testing that
arm separately after correcting a broader claim of mine.

**AND NOTHING ASKS A SECOND TIME.** An identity-blind `liveness` call sat after the verdict and could
overturn it in either direction — a matching `StillRunning`, the socket changing, then a stranger's
`Gone` read as licence to finalize and prune; or a matching `Gone` followed by a stranger's `Running`
sending a TERM to that stranger. It is deleted, and the cancel branches on the original verdict.
`pmtui-codex` separated this from the narrower interval between a validated observation and the
signal that follows it, which remains its own backlog row.

**AND THE NOTE MUST NOT WALK THE OPERATOR AROUND THE SAFEGUARD.** The kept-row note said "press d to
clear it". `pmtui-codex` followed that instruction on exactly the row this change retains:
`session --remove --yes` returned 0, the row and the working checkout disappeared, and the original
pane stayed alive, because removal compares socket NAMES and ignores a failed terminate. The
instruction predates this work; offering it immediately after identifying a different answering server
did not. Hardening removal, refusing an unsafe manual one before a kill or prune, and an explicitly
artifact-preserving forget verb are all separate changes, tracked in `docs/review-backlog.md`.

**Consequence.** The socket still goes down with the `Attempted` write, BEFORE the launch; the
identity goes down with `Started`, after it. A dashboard dying between those two writes leaves a row
whose address is known and whose server is not, and that window STAYS unknown — the recovery promote
passes `None` rather than asking who holds the socket now, because that answers with whoever is there,
which is this very defect wearing a migration costume. The write only ever sets, never clears.

A row from before the field, a server that cannot name itself, and a server naming a different process
all mean "do not delete" and nothing else: each gets its own diagnostic, and none compares EQUAL — in
particular a missing expectation never matches a missing observation. A mutation run proved nothing
was holding that last rule: making two unknowns compare equal broke no test, and it would have retired
exactly the rows with the least evidence behind them on the hosts able to supply the least.

The migration cost is accepted deliberately: a legacy row keeps its files until a person clears it by
hand. THE SCOPE IS THE JOB HARVEST ONLY. An earlier draft of this claimed nothing destructive reads a
chat child's terminal, which `pmtui-codex` corrected: `d`, `session --remove` and restart all do. The
claim is now scoped, and the chat side is a backlog row rather than something this covers.
→ "publishing an outcome and pruning its files are two authorities" (2026-12-22) for the split this
builds on.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

