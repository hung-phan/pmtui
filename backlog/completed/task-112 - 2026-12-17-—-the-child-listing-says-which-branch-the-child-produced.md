---
id: TASK-112
title: 2026-12-17 — the child listing says which branch the child produced
status: Done
assignee: []
created_date: '2027-01-02T11:02:50Z'
labels:
  - journal
dependencies: []
ordinal: 112000
workflow_history:
  - at: '2027-01-02T11:02:51Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `spawn_status.rs`: `ChildStatus` carries the receipt's `kind` and `work`
(branch, commit, touched, touched_total, uncommitted), and the plain line names the branch.
`spawn_cli.rs`: the `queued` detail names both of its causes. `skills/pmtui-spawn/SKILL.md`: the
`done` arm compares `work.touched` with the ownership named in step 2, plus a new section giving a
part's check to a second child. `skills/agent-manager-coordinator/SKILL.md`: step 2 reads
`work.branch` from the listing; step 4 dispatches the whole queue instead of counting seats it
cannot see. `docs/SPEC.md`, `docs/INTERFACES.md`, three `docs/decisions.md` entries.

**Why** — a comparison against KiroCrew's conductor mode found that our coordinator skill
contradicts its own surface: step 1 makes exactly one call, `spawn --status --json`, and step 2
then orders "Name its branch as ready for the human", which that call could not answer. Nine agents
studied both products; six of eight candidate improvements survived an adversarial pass against
`docs/decisions.md` and the DESIGN invariants, and these four are the ones scoped to land now.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -D
warnings`, `cargo test` all clean apart from a PRE-EXISTING flake: `remote::tests::fleet` fails one
test per full-suite run under parallel load, a different one each time, and it fails the same way
on stashed `main` (measured: `a_far_side_that_refuses_latches_off…`, `a_read_inside_its_deadline_
answers`, `only_a_zero_exit_from_the_far_tmux_is_an_answer_about_panes` across four runs) while
every one of them passes alone. New tests:
`status_carries_the_kind_and_the_work_the_dashboard_observed` and skill-prose assertions in
`src/skills/tests/spawn.rs` and `coordinator.rs`. NOT RUN: the ignored tmux integration suite,
`cargo audit`, and the coverage gate — recorded below as follow-ups.

**Follow-ups** — the remaining verified candidates are unlanded: a finished child bumping its
parent's `wake_generation` once per harvest sweep (so a result does not wait for a cadence tick),
and `list_receipt_ids` keeping the NEWEST receipts rather than the lowest-sorting random uuid
(`src/spawn/files.rs:359`, whose doc is wrong either way about which child a full directory drops).
Two candidates were REFUSED and should not be re-proposed without new evidence: a dashboard-run
project verify command (it would run `cargo test` on the event-loop thread, and the per-project
`config.json` it hangs on does not exist), and a best-of-N section (the part it targets already has
a prescribed route through the human, and N duplicates starve the one global ceiling of 16).
<!-- SECTION:FINAL_SUMMARY:END -->
