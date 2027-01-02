---
id: TASK-206
title: 2026-12-26 — a coordinator learns to read what its children found
status: Done
assignee: []
created_date: '2027-01-02T11:04:25Z'
labels:
  - journal
dependencies: []
ordinal: 206000
workflow_history:
  - at: '2027-01-02T11:04:26Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/spawn/prompt.rs` tells a job that `detail` is evidence its PARENT reads, not
only a person: the check it ran, what it observed, the artifact or commit holding it, and what stays
uncertain. `src/spawn/result.rs` matches the schema description to it. `skills/pmtui-spawn/SKILL.md`
names `.receipt.result.detail`, how to reach it later, and the second-child hazard of doing so.
`skills/pmtui-coordinator/SKILL.md` reads a child's evidence only when it changes a decision, and
reports which blocker holds the goal instead of listing states. `docs/INTERFACES.md` records that
the listing carries `summary` and not `detail`, and why.

**Why** — the owner asked for a coordinator that gathers findings from its children. The channel
already existed at 16 KiB and neither skill mentioned it once, so no child filled it and no parent
read it. → `docs/decisions.md`, "a child's evidence channel existed, and nothing told anyone it was
there".

**Evidence** —

- `grep -c detail` on both skills before the change: 0 and 0.
- `pmtui spawn --request-id <uuid> --json` answers `spawn: --message is required`, so the deep read
  I first proposed does not exist. I had inferred it from the `Envelope` struct without running it.
- `spawn_cli.rs:485-507` falls through to `publish_request` for a terminal receipt whose request
  file is gone, so a careless repeat makes a second child. Its own comment records that conflating
  the two questions "re-dispatched a task".
- MY FIRST DRAFT FAILED TWO GUARDS. `src/skills/tests/coordinator.rs:67` rejected `--wait` in the
  coordinator ("two copies will drift"), so the command moved to the dispatch skill.
  `src/skills/tests/spawn.rs:163` locates an error rule by its code, and my paragraph naming
  `request_conflict` captured that search and failed the assertion; the prose now names the conflict
  without the code.
- `cargo test` 3246 passed, `clippy --all-targets -D warnings` clean, `cargo audit` clean with the 5
  allowed warnings, `install_sh_test.sh` and `repo_contract_test.sh` ok, and the suite green with
  the decider hidden from `PATH`.
- `plain_language` passes, so both skills keep the 20-word sentence bound and take no em dash.

**Follow-ups** — a child's `detail` is an assertion, and nothing verifies it. The skills now tell a
reader to check a consequential claim against the named artifact, which is a habit and not a gate.
Binding a verdict to a commit is the deferred work in "a review endorses a commit, and nothing here
compares it to the head".
<!-- SECTION:FINAL_SUMMARY:END -->
