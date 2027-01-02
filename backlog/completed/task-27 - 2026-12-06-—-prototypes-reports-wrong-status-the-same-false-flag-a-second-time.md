---
id: TASK-27
title: >-
  2026-12-06 — "prototypes reports wrong status": the same false flag, a second
  time
status: Done
assignee: []
created_date: '2027-01-02T11:01:25Z'
labels:
  - journal
dependencies: []
ordinal: 27000
workflow_history:
  - at: '2027-01-02T11:01:26Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `render::terminal_known_gone` is the ONE predicate for "this row's terminal is
gone", and it is never true for a remote row. `row_offline`, the Task card's OFFLINE cue, the
Standard row's running-vs-idle bucket and `fork_refusal`'s "still working" gate all read it now
instead of `session_live` directly.

**Why** — the user found it on their own fleet: a session that was monitoring and mid-turn read
"terminal offline" and sat under PAUSED / OFFLINE. The devbox reports it correctly
(`enabled: true, autopilot, monitoring, working: true`); what it cannot report over ssh is `live`,
which the far `message --list` computes from `$TMUX`. So `live` is false for every remote row, and
four places were judging rows by it.

**Evidence** — this is the SECOND bug from that flag; the first made a running session's preview
say "no agent running there", and an independent review caught it one release earlier. Both were
hidden by the same fixture, which hand-wrote `"live":true` — a value no real host can produce. The
fixture now carries `false`, like the wire, and two tests pin the behaviour: a remote row the host
calls working is not offline and groups under AUTOPILOT, while a local row with no terminal still
reads offline, because for one the flag is real. Verified against the live devbox: `prototypes` now
renders `● monitoring [A] @devbox` under AUTOPILOT with its transcript in the preview, the header
counts `● 1 running · ○ 9 idle`, and the nine genuinely paused rows stay paused. Suite: lib 1246,
bin 1329, clippy clean.

**Follow-ups** — the lesson is the fixture, not the flag: a test value that the real wire cannot
emit hid two user-visible bugs across two releases. Anything only a remote host can produce needs
a wire check, not a hand-written fixture.

---
<!-- SECTION:FINAL_SUMMARY:END -->
