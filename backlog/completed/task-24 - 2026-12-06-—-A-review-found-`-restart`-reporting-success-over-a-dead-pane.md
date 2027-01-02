---
id: TASK-24
title: 2026-12-06 — A review found `--restart` reporting success over a dead pane
status: Done
assignee: []
created_date: '2027-01-02T11:01:22Z'
labels:
  - journal
dependencies: []
ordinal: 24000
workflow_history:
  - at: '2027-01-02T11:01:23Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — an independent review of the `r`/`f` work returned ten findings. The three that
mattered, each confirmed by me before fixing:

- `--restart` answered exit 0 `"done"` with the pane dead and nothing running. `Restarted.done` was
  hard-coded, so a failed launch, a failed `terminate` and a lost `driver.lock` race all reported
  success. `Restarted::outcome` now maps the families (0 running / 3 ask-again / 1 not coming back),
  and the CLI takes the family from it rather than from "the call returned".
- The driven arm wrote a `wake_generation` bump without asking whether any pmd would read it. On a
  host with no pmd — pmd is optional, and the remote listing works without one — `r` killed the
  agent and said "pmd was woken to start it". It now REFUSES before touching the pane when the row
  is paused (pmd reconciles enabled rows only) or when no pmd holds the daemon lease.
- A contended registry lease in the fork was reported terminal, and in `promote` it reached
  `abandon`, which terminates a child that had already launched, read the history and reported its
  own identity. Contention is now ask-again, and a running child is never discarded for it.

Four smaller ones: both confirmations delegate by the CONFIRMED id (a poll between opening the
overlay and answering it could clamp the selection onto another row, on another host); the fork's
host gate now sits in the ACTION as well as the key; `request_fork`'s stale module doc went; and
the usage list names every verb it rejects an eighth for.

Two test weaknesses, which are the reason the above shipped: `tests/integration/session_restart.rs`
read the developer's real `~/.claude` and asserted only `contains(CID)`, so it could not tell
`--resume` from a create and the branch differed per machine — it now has its own
`CLAUDE_CONFIG_DIR`, a seeded transcript, and asserts `--resume <cid>` with no `--session-id`. And
the remote stub ssh answered every verb identically, so a delegation test could not say WHICH verb
crossed; it echoes its argv now, and sending `--pause` where `--restart` was meant fails the test.

**Why** — the goal's own rule: use another agent to check the work rather than grading it myself.

**Evidence** — the strictness immediately exposed a real product bug: `TmuxDriver::terminate`
treated tmux's `error connecting to <socket> (No such file or directory)` as a failure to end a
pane, when it means there is no server at all — so a restart on a host whose tmux is not up failed
the whole verb. `session_already_gone` now covers it, with a unit test over every "nothing there"
wording and three real failures. Ten new unit tests (`Restarted::outcome`'s arms, both
pane-untouched refusals, both new verbs' parsing and exit families, a job row, an unknown id) and
the two acceptance tests still pass. Full suite: lib 1246, bin 1320, clippy clean.

**AND A FALSE CLAIM OF MINE** — the review grepped what I had asserted: `App::restart_agent` never
called `session_ops::restart`, so "one implementation behind the dashboard's `r` and
`pmtui session --restart`" was untrue, and the two had already drifted (different codex refusal
wording, pmd cycled locally and woken remotely, `claude_home` passed locally and `None` remotely).
The doc comments and `AGENTS.md` now say what is true, and `docs/decisions.md` records the drift
and what closes it.

**Follow-ups** — fold `restart_agent` onto `session_ops::restart`. That is the one finding I
deferred rather than fixed: 153 lines with its own tests pinning the pmd cycle, and the honest
order was to stop claiming otherwise first.

---
<!-- SECTION:FINAL_SUMMARY:END -->
