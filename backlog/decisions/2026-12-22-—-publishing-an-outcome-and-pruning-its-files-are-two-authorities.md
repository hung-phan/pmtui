---
id: decision-215
title: 2026-12-22 — publishing an outcome and pruning its files are two authorities
date: '2027-01-02T10:58:02Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** A finished job's OUTCOME and its FILES are settled by different evidence. The wrapper's
own exit signal is authority for the outcome, so the parent is answered from it even when no server
answers. Only a server's `Gone` is authority for the cleanup, because only a server can say whether a
person is attached to that pane — so an unattested frame publishes the receipt, keeps the row, the
log and the worktree, and leaves the prune to the frame that finally gets an answer. The receipt is
durable, so `job_terminal_answer` resumes the cleanup; that is the same resume a contended registry
lease already relies on. `stop_cancelled_job` carries the same split as `CancelStep::FinishedUnseen`.

**Evidence.** `pmtui-codex`'s third real control, after it cleared the first two: an inert job in a
clean worktree, `remain-on-exit` on that private pane, a SECOND tmux client attached to it, the
foreground command exited normally and the wrapper wrote `job.done=0`. It then made the recorded
socket pathname unreachable WITHOUT disconnecting the client, and querying the same server at its
relocated socket still showed that client attached. The rule published `Done`, removed the row and
DELETED the checkout while the pane and its client were still there — a violation of
`docs/SPEC.md`'s "MUST NOT retire a job while a person is attached", with no forged file and no
still-running engine. pmtui does not set `remain-on-exit`, but a user's own `~/.tmux.conf` does, and
this repository already carries several tests for corpse panes.

**Alternative rejected.** Fixing the attachment guard. `has_clients(…).unwrap_or(false)` read a
failed list as "nobody is attached", which is the unsafe direction and the only caller in the tree
that chose it. Flipping it to `unwrap_or(true)`, which every other caller uses, strands the ordinary
completion instead: a server that exited with its last pane cannot answer `list-clients` either. A
second read of the same unreachable socket cannot separate "that server ended" from "that socket
moved" — `pmtui-codex`'s words, and the reason the guard was REMOVED rather than repaired. On the two
paths that reach it the question has no answer worth having: a `Gone` session cannot have a client,
and nothing that failed `liveness` will answer `list-clients`.

**Consequence, and the cost this accepts.** A job that was the only thing on its server leaves a
kept, disabled row and its worktree until a server speaks or a human presses `d`. In ordinary use the
agent server hosts the user's other terminals and answers `Gone`, so the cleanup happens on the next
frame; the stranded case needs that server to have had nothing else on it. The 2026-12-21 entry's
warning about stranding the common case is about the PARENT'S ANSWER, which this preserves. A second
attestation route is a `docs/review-backlog.md` row, raised by the review subagent that found this
cost.

**It also corrects the entry below it.** "only the wrapper's exit is a completion, and both paths
read the same one" (2026-12-22) claims an `Unasked` endpoint has one meaning for both paths. That was
FALSE as written: the harvest collapsed `Err` into silence with `unwrap_or(Unasked)` while the cancel
left `Err` in its `Waiting` arm, so a tmux that could not be run finished a job on one path and
stalled it for ever on the other. `Err` now joins the completion arm, and
`a_cancel_is_settled_by_the_wrappers_exit_when_tmux_cannot_be_run` pins it. The same entry's
"PARSED, not `exists()`" is superseded too: the wrapper's last line is a `mv` that runs even when
`echo $? >{done}.code` failed, so it publishes an EMPTY signal deliberately, and demanding a parseable
integer deferred such a row on every frame for ever. The four-state `read_done_signal` is now shared,
and for a JOB only `Absent` means "not finished".

That is a JOB POLICY, and `pmtui-codex` corrected an overstatement of it here: `tmux::observe` does
NOT read an empty signal as finished. It maps empty to `DoneSignal::Pending`, checks liveness, and
calls it `Orphaned` only once the session is also gone (`src/tmux/driver.rs`). What the wrapper's
atomic empty marker authorizes is PUBLISHING an outcome — never retirement. The split above is what
keeps those apart.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

