---
id: TASK-18
title: 2026-12-06 — An independent review found 6 real defects in the remote path
status: Done
assignee: []
created_date: '2027-01-02T11:01:16Z'
labels:
  - journal
dependencies: []
ordinal: 18000
workflow_history:
  - at: '2027-01-02T11:01:17Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — an independent reviewer agent audited `main...remote-transport`. It returned 14
findings and cleared the code I was least sure of. Fixed so far, each verified by me first:

- A PAUSED REMOTE ROW COULD NEVER BE RESUMED. `request_attach` returned into an ssh attach before
  the `!enabled -> resume` branch, and `--resume` had no caller at all. SPEC promised resume.
- `session_argv` dropped `--socket`, so a host on a non-default socket had `--message` probe the
  wrong tmux server and `--remove` terminate a pane there while purging the real session's state.
- `SendTarget` now carries its `host`. An id is not unique across a fleet, and routing by id let
  `plan_send` skip every LOCAL gate for a local row sharing a remote row's id.
- The `ControlPath` guard measured the template, not the 40-character `%C` expansion.
- `update_argv` had no multiplexing while a test claimed every form did — it was omitted from the
  test's own loop.
- AGENTS.md and SPEC both listed only `r`/`v` as refusing on a remote row; `f` refuses too.

**Why** — the goal asks for outside verification so I do not grade my own work kindly. It was
worth it: two of these (the resume gap and the id routing) are user-visible, and the id one breaks
a stated pane-input invariant.

**Evidence** — reviewer ran fmt/clippy/the full suite itself and proved two findings with throwaway
probe tests. It CLEARED `reflow_line_cols`/`truncate_cols` of panics, dropped text and reachable
infinite loops, and cleared the ssh quoting including `attach_argv`'s unquoted `;`. Local after my
fixes: lib 1243/0, bin 1292/0, integration 16/0, clippy 0.

**Fixed since** — the delegated pause now writes all three (`session_ops::pause`, one
implementation shared with the dashboard's `p`, idempotent for retry-safety), and the value guard
tests `KNOWN_FLAGS` rather than a leading dash, so `--force a rebuild` is delivered instead of
answered with `usage_error`. Both reproduced against a scratch registry first.

**Follow-ups, open** — a dead far pane renders "loading from the host…" forever (`has_session_argv`
has no caller, and the listing's `live` is already in hand);
`config.json`/`control.json`/`answers.json` take no write lease, which matters now that two pmtui
processes write them — a lost `append_answer` silently drops a human's answer. It also disputes my explanation of the Ctrl+Q fix — the
multiplexing and the repaint landed in ONE commit, so the clean frame I measured cannot be
attributed to either, and its lead (ControlPersist forking a master into pmtui's process group
without setsid) is untested.

**A process mistake of mine** — `git add -A` while the reviewer agent was editing the tree swept
its temporary probe tests into commit `5e0c40c`; `d9fa289` removed them. Net correct and the
squash-merge collapses it, but do not stage everything while an agent holds the repo.

---
<!-- SECTION:FINAL_SUMMARY:END -->
