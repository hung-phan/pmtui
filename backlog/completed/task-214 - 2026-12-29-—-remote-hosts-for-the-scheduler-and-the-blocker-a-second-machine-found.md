---
id: TASK-214
title: >-
  2026-12-29 — remote hosts for the scheduler, and the blocker a second machine
  found
status: Done
assignee: []
created_date: '2027-01-02T11:04:33Z'
labels:
  - journal
dependencies: []
ordinal: 214000
workflow_history:
  - at: '2027-01-02T11:04:34Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `pmtui schedule`, a new top-level command, plus a tmux server scheduled jobs own.

- `src/bin/pmtui/schedule_cli.rs`: `--list`, `--create`, `--edit`, `--delete`, `--enable`,
  `--disable`. This is the surface a far dashboard delegates to over ssh. 32 tests, each
  mutation-checked on its own.
- `src/scheduler.rs`: `job_socket(registry)`, and a scheduled job now launches there with
  `exit-empty off` so the server outlives it and can still answer the cleanup attestation.
- `src/bin/pmtui/app/schedule.rs`: one home expansion, shared with the CLI instead of copied.

**Why** — the owner asked whether the scheduler had been tested against a remote host. It had not,
and it was worse than untested: there is no host awareness anywhere in it, so `3` reads as a
fleet-wide view while covering one machine. The pmtui session on the owner's OTHER machine confirmed
that from the user's side and added the part I had not seen — the header above the task list still
shows fleet-wide counts fetched from this host over ssh, so one screen mixes a fleet count with a
local-only list.

That same machine then found a blocker by controlled experiment: two jobs at the same moment, same
task, separate registries and private sockets, with ONE variable, whether another tmux session shared
the agent server. Alone, the row survived 240 seconds of one-second polling after `done`; with one
extra `sleep 900` session it retired inside the same poll. A spawned child has its PARENT'S terminal
on that server; a scheduled task has no parent, so the server exits with the job and nothing ever
attests it. One unremovable row per day.

**Evidence** — I proposed letting a proven process exit authorise retirement while attestation stayed
required for the kill. `pmtui-codex` refuted all three premises from the source, and the guard
stayed: a genuine exit 0 has been measured coexisting with a live pane and an ATTACHED client on a
moved socket, the wrapper does not wait for detached helpers that closed the pipeline fds, and
`job.done` is job-writable and not writer-authenticated. The fix makes the attestation answerable
instead. → `docs/decisions.md`, "scheduled jobs get their own tmux server, kept answering" and
"a proven process exit does NOT authorise cleanup, and the done signal is not evidence".

The negative control is the real test: widening `may_prune` to accept `NobodyAnswered` makes
`a_finished_job_whose_server_cannot_be_reached_keeps_its_row_log_and_checkout` fail at once, with the
row retired while a client is still attached.

One latent bug fell out of it that no test would have found: Enter on a RUNNING scheduled job read
the live pane as absent, and would have started a SECOND interactive agent in the job's own checkout.

**Follow-ups** — remote FETCH and tab aggregation are not built yet, so `3` is still local-only. The
jobs server lingers for ever once created, one idle tmux process per registry, deliberately: killing
it could race a job that outlives the dashboard. A one-off test flake was reported in the sweep tests
and did not reproduce in 8 runs, with the reporter's own mutation runs touching the tree at the time.
<!-- SECTION:FINAL_SUMMARY:END -->
