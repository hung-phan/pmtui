---
id: TASK-144
title: 2026-12-18 — GUIDE is organised by task, in plain English
status: Done
assignee: []
created_date: '2027-01-02T11:03:22Z'
labels:
  - journal
dependencies: []
ordinal: 144000
workflow_history:
  - at: '2027-01-02T11:03:23Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/GUIDE.md` is rewritten in ASD-STE100-style English and organised by what a
user does: start a session, watch it, answer a decision, attach, send a message, steer Autopilot, work
with jobs and peers, remote hosts, settings, troubleshooting and the FAQ. Each task is short numbered
steps. It drops rationale, history and internals that SPEC, DESIGN and decisions.md already hold (the
heartbeat loop, checkpoint rules, the ssh 1.86s measurement, the 100×150 attach measurement, the
installer self-repair reasoning, the Codex identity history, the workbench prototype link). One rule
that no owning doc held moved to `docs/DESIGN.md` §2: pmd proves a menu is live by moving its
highlight before it presses Enter. The `#faq` anchor that README links to is kept.

Fixed against the code: the key table lacked `a` (apply), `Esc` (quit), `y` (confirm) and the
cadence range 60s..24h. The directive section said `Ctrl+E` and `Ctrl+X` where the field binds
`Ctrl+X Ctrl+E` and `Ctrl+X Ctrl+R`. The goal section said a remote goal field opens empty, but it
opens on the far host's text (`App` steering fetch). The remote-row table lacked `v`, which is now
delegated, and `n`. The link to `SPEC.md#6-decision-authority-and-safety` was dead: it is now
`#7-who-decides-and-safety`.
A review then found more, also fixed: the create-form rows are `Model`, `Autonomy`, `Name`,
`Cadence`, `Decider` and `Decider Model` (`render/create.rs`), not "Worker Model" and "the mode".
`a` also refuses on a remote row (`lifecycle.rs`). `q`/`Esc` return to Sessions from Tasks and
Settings (`keys.rs`). `enter` only resumes a paused row. The `◐ N need you` count is in the top bar
(`render/status.rs`), and the keys are in the keybar. Restored: the decider defaults to claude, the
`theme` id in `pmtui.json`, `pmd --notify` transports, that nothing edits your `AGENTS.md`, the ssh
socket folders (`remote/host.rs`), and the cadence steps and input format (`edit.rs` parse_cadence).

**Why** — the guide had 9,132 words and mixed usage with design rationale and history.

**Evidence** — the guide now has about 5,660 words. `ste-lint.py docs/GUIDE.md`: 0 hard findings (7
advisory: adjectival passives and a false-positive "has uncommitted"), down from 120 hard.
`bash tests/repo_contract_test.sh` ok. `cargo test --lib`: 1352 passed, and `cargo test --lib skills`: 34 passed after the review fixes. Every in-guide anchor was
checked against the headings. Keys were checked against `src/bin/pmtui/bindings.rs` and `keys.rs`;
flags against `pmtui --help`, `pmd --help`, `pmtui spawn --help`, `pmtui message --help` and
`install.sh --help`. The ignored tmux suite was not run: no code changed.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
