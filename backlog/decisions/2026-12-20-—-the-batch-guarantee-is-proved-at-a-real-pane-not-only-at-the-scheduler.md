---
id: decision-200
title: >-
  2026-12-20 — the batch guarantee is proved at a real pane, not only at the
  scheduler
date: '2027-01-02T10:57:44Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `one_marker_with_two_decisions_is_delivered_once_with_both_answers`
  (`tests/integration/job_scheduler.rs`) drives a real tmux pane with a shell `claude` that records
  every line it receives. It asserts three things from WHAT THE AGENT RECEIVED: one report carrying
  two stops parks as ONE batch; answering one decision delivers NOTHING and does not put that answer
  on the pane; closing the batch produces EXACTLY ONE more delivery, carrying both answers.
- **Why** — the guarantee was pinned only by `job_engine/tests/stops.rs:94`, against a seeded ledger
  and a `FakeDriver`. That proves what the scheduler believed it sent. It cannot prove that a real
  worker's report produces one batch, that a partial answer types nothing at the pane, or that the
  text reaches the agent. Every defect this area shipped was found by a peer READING a diff, which is
  not a test strategy.
- **Rejected** — asserting on `sent_keys` from the driver, which is the `FakeDriver` assertion one
  layer up and still never touches tmux. Also rejected: counting deliveries from the ledger's events,
  which is the harness's own account of itself; the count comes from the agent's transcript instead.
- **Consequence** — the stub pins the delivery opener ("You are a long-running agent") as the
  countable unit, so a change to the nudge preamble will fail this test rather than silently stop
  counting. Mutation-verified: disabling the `still_blocking` hold in `on_blocked` makes the agent
  receive two deliveries instead of one, and the test reports it at the pane.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

