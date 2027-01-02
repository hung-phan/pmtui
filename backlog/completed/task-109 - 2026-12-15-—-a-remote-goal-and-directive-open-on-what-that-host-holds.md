---
id: TASK-109
title: 2026-12-15 — a remote goal and directive open on what that host holds
status: Done
assignee: []
created_date: '2027-01-02T11:02:47Z'
labels:
  - journal
dependencies: []
ordinal: 109000
workflow_history:
  - at: '2027-01-02T11:02:48Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed**
- `pmtui session --steering` (read), `--directive <text>` and `--rescind-directive`
  (`session_cli.rs`, `session_ops.rs`).
- `g`, `m`'s goal prompt and `i` on a remote row seed their field from `--steering`; `i` saves,
  rescinds and round-trips `$EDITOR` through the new verbs (`app/prompts.rs`, `app/remote_ops.rs`,
  `main.rs`). `i`'s chip is offered on a remote Autopilot row.
- SPEC, INTERFACES, GUIDE, DESIGN and AGENTS updated.

**Why** — asked for: the remote goal field always opened empty, and `i` refused a remote row.

**Evidence** — new CLI and remote-gate tests; the existing far-goal tests now count WRITES (the
read is new). A real pmtui against a stub `ssh` over a scratch far registry showed the far goal in
`g`, wrote an `i` edit to the far `directive.md`, and `^X^R` removed it. fmt, clippy and
`cargo test` pass; `a_preview_lands_and_is_then_cached` failed once in a full run and passed 3/3
alone (the known load flake).

An independent review found that the first filter dropped TABS, so an unedited Enter rewrote a
tab-indented far goal; tabs are kept, an unedited save sends nothing, and bidi and zero-width
characters are dropped too. Two more tests cover it, and the failed-read path.

**Follow-ups** — the user reports that a remote session created on Autopilot does not start until
something is done on its host; next, on its own branch.
<!-- SECTION:FINAL_SUMMARY:END -->
