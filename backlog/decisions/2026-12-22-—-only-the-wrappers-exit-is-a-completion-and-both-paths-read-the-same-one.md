---
id: decision-213
title: >-
  2026-12-22 — only the wrapper's exit is a completion, and both paths read the
  same one
date: '2027-01-02T10:58:00Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** A job's completion, on a frame where no tmux server answered, is proved by ONE thing:
its wrapper's own exit signal, parsed as an integer. Not by a `result` line in its log. The harvest
and `stop_cancelled_job` consult the same check (`job_wrapper_finished`), so an `Unasked` endpoint
has one meaning for both: `Running` preserves the checkout, `Gone` harvests as before, and silence
settles only against that marker.

**Evidence.** `pmtui-codex` ran two real private-tmux controls in a disposable git worktree. An
inert claude emitted a valid schema result and deliberately kept running, with no done-signal
written. With its endpoint reachable the row was correctly kept: `ready`, pane alive, checkout
present. With the SAME job and only the recorded socket pathname made temporarily unavailable, the
earlier rule answered the parent `done`, removed the row and DELETED the checkout while the original
pane was still alive. `wrapper_script` (`src/tmux/real.rs:208`) waits for the command and tee
pipeline and only then publishes `job.done` with a final `mv`, so the result line precedes the exit
by the whole tail of the run.

The inverse was measured in the same round: with a wrapper exit recorded and the child's server
naturally gone, a cancel queued before the child started left the row `ready` for ever, because
`stop_cancelled_job` returned `Waiting` on `Unasked` before reaching the result-wins check. The
ordinary completion proof could never help a cancel that lost the race.

**Alternative rejected.** Treating a streaming result as equivalent to the exit signal — which is
what the shipped rule did. It is cheap and usually right, and when it is wrong it deletes a running
job's working tree. Also rejected: `job.done` existing (`.exists()`) rather than parsing. The
wrapper publishes that path with a rename, but an empty or truncated file is not an exit code, and
reading the contents costs the same call.

**Consequence.** `job_wrapper_finished` must keep consulting the done-signal ALONE. Re-adding
`job_result_of` to it restores the measured data loss; a mutation that does exactly that kills
`a_result_streamed_without_a_wrapper_exit_does_not_retire_a_silent_row` and nothing else. The
cancel arm's guard is likewise load-bearing in both directions: removing the arm strands the cancel,
and dropping its `if wrapper_finished` answers `cancelled` from silence.
→ "a server that did not answer has not said no" (2026-12-21) for the tri-state this builds on.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

