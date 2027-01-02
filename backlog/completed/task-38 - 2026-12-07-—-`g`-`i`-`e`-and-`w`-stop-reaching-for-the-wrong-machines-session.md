---
id: TASK-38
title: >-
  2026-12-07 — `g`, `i`, `e` and `w` stop reaching for the wrong machine's
  session
status: Done
assignee: []
created_date: '2027-01-02T11:01:36Z'
labels:
  - journal
dependencies: []
ordinal: 38000
workflow_history:
  - at: '2027-01-02T11:01:37Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `selected_brief`, `selected_directive` and `begin_model_pick` call
`refuse_if_remote` first, so the goal, the directive and both model pickers refuse a remote row and
name its host. `render_preview` gates its own id-only lookup on `v.host.is_none()`. The five
refusing keys move to new `Applies::LocalAutopilot`/`LocalAgentLoop` chip variants so the keybar
stops offering them on a remote row. Four tests in `src/bin/pmtui/tests/remote_gates.rs`, and
`AGENTS.md`, `docs/SPEC.md`, `docs/GUIDE.md` and `README.md` all said something false about this
invariant and now do not.

**Why** — all three resolved the selected session by id ALONE against this machine's registry, while
`refresh` keys the selection on `(host, id)` precisely because two hosts can hold one id. With no
local namesake the human got `<id> is gone from the list`; with one, the overlay opened on the LOCAL
session and a save wrote its `brief.md`, `directive.md` or `config.json`. `AGENTS.md` had already
asked for this gate for `e`/`w` by name.

**Evidence** — `cargo test --all-targets -- --test-threads=1` green; fmt and clippy clean. Both
tests checked by reverting the gates: the collision test then reports status `ready`, meaning the
goal overlay opened on the namesake. The wording defect in the refusals was found by pressing the
keys on the REAL devbox row, not by the suite.

**THE LOCAL COVERAGE GATE IS NOT AUTHORITATIVE ON THIS MACHINE, and two drafts of this entry got
that wrong in opposite directions.** `bash tests/coverage_test.sh` exits 1 here, naming
`app/autopilot.rs` (93.28% regions) and `app/prompts.rs` (93.98%) as below the 95% per-file floor;
a draft then recorded that as a pre-existing RED on `main`. It is not. CI's `tests` job IS that
script, and it is green on `main` at 143597d — the exact commit this branched from — with no
per-file failure line. The difference is the measurement: this machine has no `rustup`, so
`cargo-llvm-cov` runs against Homebrew LLVM 23.1.7 while the profiles are written by rustc 1.100's
own LLVM, and the region counts disagree. So the local figures are good for COMPARING two trees
(same tool both sides: identical missed-region counts, +0.08 points each, every added region
covered) and worthless as an absolute against the 95% bar. CI owns that bar. The earlier claim in
this journal that the gate "is now runnable locally" is true only in the comparative sense.

**Follow-ups** — four sites of the same family are deliberately out of this change and listed in
`docs/decisions.md`: the create form's prefill, two id-only selection lookups, the switcher's label,
and two id-only caches. `RemoteFleet::add` still spawns a poll thread, so two settings
tests send real ssh to `.invalid` names.
<!-- SECTION:FINAL_SUMMARY:END -->
