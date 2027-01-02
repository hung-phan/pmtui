---
id: decision-342
title: a consult starts on a machine with no `timeout`
date: '2027-01-02T11:00:46Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01.

**Chosen:** a consult's argv runs a one-line `/bin/sh` script. It executes the engine under
`timeout` where that command exists, and directly where it does not.

**Evidence:** macOS ships no `timeout`; on a Mac it comes from Homebrew coreutils. With a PATH that
lacks it, `supervisor_answers_from_the_goal_over_real_tmux` and
`supervisor_selects_a_live_multi_choice_end_to_end_over_real_tmux` failed in three of three runs:
the engine was never started and the consult's log was empty. Both pass with it on the PATH. So on
such a Mac the decider never ran and every decision went to the human.

**What bounds a consult without it:** the harness's own reap deadline, 210 seconds, which ends the
consult's terminal. The shell bound is 180 seconds, so the cost is 30 seconds on a hung consult, and
a less exact reason in the ledger.

**Rejected: require coreutils.** Nothing told a person that the decider was missing, and an install
step for a second safety net is not worth it.

**Rejected: choose in Rust with `binary_on_path`.** pmd's PATH is not the pane's, and the pane is
where the command runs.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

