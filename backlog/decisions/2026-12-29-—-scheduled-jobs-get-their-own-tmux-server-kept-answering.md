---
id: decision-279
title: 2026-12-29 — scheduled jobs get their own tmux server, kept answering
date: '2027-01-02T10:59:23Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** a scheduled job launches on `scheduler::job_socket(registry)`, a server named
`pm-sched-<16 hex>` from the registry path, which pmtui creates with `exit-empty off` so it OUTLIVES
its last job. The now-empty server still answers `observe_server` with its identity and
`present: false`, which is `Attested::ThisLaunchIsGone`, so the row retires through the existing path
with the cleanup guard untouched.

**Evidence:** the row of a finished scheduled job never left on a machine with nothing else on the
agent server. See "a proven process exit does NOT authorise cleanup, and the done signal is not
evidence" (2026-12-29) for the measurement and for why weakening the guard was refused. This makes
the attestation ANSWERABLE instead: `tests/integration/driver.rs` already proved an empty live server
answers with its identity and `present: false`.

`start-server` and `set-option -s exit-empty off` go in ONE command sequence, because a default
server started with no sessions exits again at once — measured by hand on tmux 3.6a before the code
was written. It runs in `launch_child` BEFORE the launch is committed and long before the pane
exists, so the option is in force before the job can exit.

**Alternative rejected:** `exit-empty off` on the shared AGENT server, which is the one-line version
and fixes every lone job. It is a SERVER-WIDE option on a server a human attaches to by hand, so it
would silently stop that server exiting with its last session. Also rejected: an inert keeper session
or a fleet row, which the empty-server answer makes unnecessary.

**Consequence:** THE JOBS SERVER LINGERS FOR EVER once created — one idle tmux process per registry.
Nothing kills it, deliberately: killing it could race a job that outlives the dashboard. A row's
server is read from its OWN `launch.socket` and never re-derived, so a row created by an older build
still answers on the agent socket and nothing changes for it. `d`, Enter and the kill all resolve the
row's own server; without that, Enter on a RUNNING scheduled job read the live pane as absent and
would have started a SECOND interactive agent in the job's own checkout — found by the agent that
built this, not by a test. The negative control is what pins the guard: widening `may_prune` to
accept `NobodyAnswered` makes
`a_finished_job_whose_server_cannot_be_reached_keeps_its_row_log_and_checkout` fail at once, with the
row retired while a client is still attached.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

