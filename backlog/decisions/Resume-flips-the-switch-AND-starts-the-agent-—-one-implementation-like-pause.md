---
id: decision-137
title: Resume flips the switch AND starts the agent — one implementation, like pause
date: '2027-01-02T10:56:30Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Session state lifecycle" group in `docs/decisions.md`.

- **Decision** — `session_ops::resume` is the ONE implementation, shared by the dashboard's `Enter`
  on a paused row and `pmtui session --resume`. `App::resume_session` is FOLDED onto it, the way
  `App::restart_agent` is folded onto `session_ops::restart`.
- **The bug the human reported** — "for a pause session, when i resume the remote session, it
  doesn't display anything, and render the color red on status. i have to go to the host to press
  enter into pmtui to fix it. after that it works well".
- **Cause** — `pause` KILLS the agent, so re-enabling the row on its own leaves a session with
  nothing running in it. The LOCAL path always knew that: `resume_session` started the agent, and
  its own comment records the earlier fix ("re-enabling the row on its own left a session with
  nothing running in it — and on Standard nothing ever would"). The DELEGATED verb was
  `set_enabled(reg_path, id, true)` alone. So a paused remote row came back `enabled` with a dead
  pane — the dashboard drew it red with an empty preview — and on Standard nothing would ever
  start it. Pressing `Enter` in that host's own pmtui ran the local path, which is why a walk to
  the machine fixed it.
- **THIS IS THE PAUSE LESSON, UNLEARNED ON THE OTHER SIDE.** `docs/decisions.md` already records
  "`p` writes both switches", and AGENTS states "A DELEGATED PAUSE WRITES BOTH SWITCHES AND ENDS
  THE AGENT. `session_ops::pause` is the ONE implementation, shared by `p` and `--pause`". Pause
  got a shared implementation after exactly this defect; resume kept two, and the two drifted. The
  fold is the fix — patching only the CLI would have left the trap set for the next change.
- **A DRIVEN ROW IS pmd'S TO START.** Resume wakes it through `control.json`
  (`edit::start_driving_now`) rather than launching behind its back, and `pmd_ready` is the
  CALLER's answer for the reason it is in `RestartRequest`: a dashboard may start a pmd because a
  human pressed a key on this machine, while a CLI on somebody else's may not.
- **AND IT REFUSES RATHER THAN CLAIMING SUCCESS.** `Resumed::outcome` mirrors
  `Restarted::outcome`: a row enabled with nothing to start it is a failure that arrives half-way,
  not a `done`. "Resumed" over a session where nothing runs is the dishonest half of the original
  bug, so an absent pmd and a failed launch both come back as refusals, with "already starting"
  retryable as it is for a restart.
- **IDEMPOTENT**, because `--resume` must be retry-safe and because a human presses Enter again on
  a row whose pane died: an already-enabled row still has its agent started — EXCEPT that a live
  agent is left alone, below.
- **A LIVE AGENT IS LEFT ALONE, AND THE HARM IS A REGISTRY WRITE.** This guard was carried by the
  retired `start_after_lifecycle_key`, the fold dropped it, and it had no entry here — so it is
  written down now, in the place the next reader will look. `TmuxDriver::launch_interactive` is
  IDEMPOTENT (`LaunchOutcome::AlreadyAlive`), so real tmux never starts a second process; but
  `launch::start_undriven` cannot tell that from a fresh start, so with no recorded conversation id
  it treats the id as MINTED and `seed_conversation_id` writes a brand-new uuid into
  `registry.json` as the live session's conversation — an id that agent never had. The next
  `r`/`--restart` resumes on that bogus id and the human's chat is unreachable. Reachable because
  resume does not end the pane first (unlike `restart`) and `pause`'s pane kill is best-effort and
  says so. My first comment on the guard claimed it stopped a second agent; review corrected that —
  `FakePane` is not idempotent, which is why the revert experiment looked that way.
- **`Resumed::already_running` IS A THIRD STATE, not an overload.** `started: None` already means
  "pmd owns the launch and was woken", so the live-pane guard returning `None` made the caller
  print "resumed on Autopilot" for a Standard row, with a pmd diagnostic attached.
- **`ensure_daemon` IS GATED ON THE ROW BEING DRIVEN**, and `pmd_ready` comes from
  `DaemonEnsure::is_up()` rather than the daemon lease. Two defects the fold introduced, found by
  review: `ensure_daemon` SPAWNS a detached pmd and takes the machine-global owner lease, so
  running it unconditionally meant resuming a Standard row started the supervisor for every OTHER
  enabled project — against the rule `restart_agent` obeys three lines away, and already pinned for
  `r` by `restarting_a_standard_row_leaves_the_shared_daemon_alone`. And a lease read answers "no
  pmd" about a daemon this dashboard just spawned, because `spawn` returns before the child flocks
  anything — so the human was told to start what had just been started, in remote-speak, on a local
  row. The gate lived in the CALLER, which is why diffing the retired helper alone missed it.
- **THE RELOCATED WARNING ARM WAS NOT ACTUALLY PINNED, and the claim that it was is corrected
  here.** Review replaced three status arms with `unreachable!()` and all 1371 tests still passed:
  `a_resume_outcome_names_the_family_of_every_arm` covers `Resumed::outcome`, a DIFFERENT function,
  and asserts neither the wording nor the side effect the running arms perform (clearing the
  un-submitted first Message). The formatter is now extracted as `App::resume_status`, for the
  reason `standard_start_status` is, and
  `every_resume_status_arm_is_worded_and_clears_the_first_message_when_it_started` walks all seven
  arms including that side effect and the case where it must NOT happen.
- **Consequence** — three tests mirror pause's own
  (`resume_starts_a_standard_rows_agent_and_does_not_only_flip_the_switch`,
  `resuming_a_driven_row_with_no_pmd_refuses_rather_than_claiming_success`,
  `resuming_an_already_enabled_row_still_starts_its_agent`), and all three fail when resume is
  reverted to the switch alone. The dashboard's status keeps its own wording, phrased like
  `restart_agent`'s, and adds its `could not resume {id}` prefix only when the refusal does not
  already name the row — `start_refusal` returns a whole sentence that does.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

