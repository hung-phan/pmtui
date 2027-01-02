---
id: decision-188
title: 2026-12-18 — skill wording fixed from a scenario test
date: '2027-01-02T10:57:30Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — fixed six misreadings a role-playing agent made from the skills alone: `queued` is
  re-asked with the dispatch command (it is absent from `spawn --status`); polling reads "check once
  at each later pause or wake"; a `done` child runs both `pmtui-spawn` checks and an ownership breach
  goes to `blockers`; children at work mean a `monitoring` marker, tracked in `in_progress`, not
  `activities`; the coordinator "never declares the project finished" and asks with `confirm_done`;
  a new attempt needs a new id only after the human says so. Then, at the human's "fix everything
  before release 0.3.30", the rest:
  - a re-ask needs the same id and every argument (`SpawnArgs`: message, title, name, dir, agent,
    model, kind), so the coordinator keeps them in one `dispatched.md` next to its checkpoint;
    `--wait` is not compared (`args_hash` omits it);
  - blockers go in the `status` line while other children run; a blocked marker only when a decision
    gates more work or nothing is in flight (a far-machine `capability` stop too); one stop per
    blocker, with a named `kind` (`ambiguity` for a child's question, `merge` for work that did not
    land, `stuck` for an ownership breach, whose commit may have landed, and for a run with no
    result); cancelled or failed children need no stop. Matches `policy::decide_kind`;
  - a peer's request is declined when it conflicts and accepted only when it serves the
    coordinator's own goal, "not only because a peer asked" — `pmtui-message`'s rule; `pmtui-spawn`'s
    far-machine line now quotes that rule instead of paraphrasing it;
  - `policy::ALWAYS_HARD_KINDS` gains `stuck` and `capability`: the typed floor already forced them
    Hard, the string table the dashboard reads did not, so a low-labelled `stuck` stop was gated Hard
    but could render non-hard;
  - a coordinator dispatches a long test run as a child;
  - the several-children loop prints each id and drops the `&`/`wait`, since `--wait 0` returns at once;
  - `needs_attention` says the human attaches through the child's row;
  - a marker carries one stop per decision (the coordinator's "one decision at a time" became "one
    decision per stop"); a `confirm_done` stop always reaches the human (`ConfirmDone` is forced
    hard), with `local` scope, `irreversible`, `ordinary` effect, since closing removes the session;
  - `queued` no longer reads "the child still works": no child exists yet;
  - the decider says "Verify each claim" under its "Verify" heading (decider benchmark run).
- **Why** — the human asked to check the prompts, to decide and test rather than ask, and then to
  fix everything before v0.3.30. The test: a fresh agent read only the three skills and acted out ten
  situations; 18 findings, all addressed.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

