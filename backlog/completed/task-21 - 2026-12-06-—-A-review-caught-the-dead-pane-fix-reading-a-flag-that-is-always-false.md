---
id: TASK-21
title: >-
  2026-12-06 — A review caught the dead-pane fix reading a flag that is always
  false
status: Done
assignee: []
created_date: '2027-01-02T11:01:19Z'
labels:
  - journal
dependencies: []
ordinal: 21000
workflow_history:
  - at: '2027-01-02T11:01:20Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the second independent review of this branch returned ten findings. The first
one was that my own D5 fix was wrong in production, and it was right.

- `RemoteFleet::pane_gone` now answers "is that pane there" from the exit code of the
  `capture-pane` the preview already runs (`Capture::{Text,NoPane,Unreachable}`). The preview reads
  that instead of the listing's `live` flag, and an ENABLED row with no pane is told its host has
  not started it rather than to press Enter — Enter attaches on an enabled remote row.
- `App::preview_capture`'s key gained the flag that decides the Empty message, as its own comment
  requires.
- The dashboard's own answer path (`app/prompts.rs`) uses `try_append_answer` and, on a contended
  inbox, REOPENS the overlay with the typed text kept. Half the D7 fix had landed: `pmtui session
  --answer` reported contention as retryable while the dashboard still dropped the prose into a
  status line.
- `session_ops::answer`'s refusal names the session and the stop again.
- `tests/integration/terminal_handoff.rs` now claims only what deleting each piece proves.
- Doc fixes: `SessionSummary::live` records where it is meaningless, `UpdateError::Unreadable` is
  no longer "the registry".

**Why** — `message_cli::run_list` computes `live` from `$TMUX`, and `list_argv` runs a
non-interactive `ssh host -- pmtui message --list --json`, which has none. So `live` arrives
`false` for every row and my arm fired on live rows too.

**Evidence** — measured against the real dev desktop: all ten rows `live: false`, including
`prototypes` whose transcript was rendering in the dashboard at that moment. After the fix, driven
as a user on a scratch registry: the paused `pmtui-codex` row reads `no agent running there —
press Enter to resume it`, and `prototypes` shows its live transcript and never claims to be
stopped. Four new tests: the exit-code classification (0/1/255/signal), "unknown is not gone", the
two message arms, and a really-held lock making the dashboard keep the human's words. The
attribution claims in the handoff test were re-measured by deleting each reset: `ESC [ r` is
attributable (the pane stays scrolling in rows 1..9 without it), the charset and cursor resets are
NOT — the test passes without either, even with the child shifting into G1. Said so in the test.

**Follow-ups** — the reviewer's point that the inbox lock sits inside agent-writable space stands,
and is recorded as pre-existing: `read_json_or` propagates a parse error, so an agent could already
deny its own answer channel by corrupting `answers.json`. `r` and `f` still refuse on a remote row.

---
<!-- SECTION:FINAL_SUMMARY:END -->
